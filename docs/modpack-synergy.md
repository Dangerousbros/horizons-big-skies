# Modpack synergy: Ranges, Big Skies and Horizon Wilds on one Nightly

Branch `claude/modpack-synergy`. Everything here runs on the official Horizon Nightly 2026-11-08 (`fdc87ae`), built
from the read-only source `horizon-native-work/src-fdc87ae`. Nothing is pushed or merged.

## 1. How each mod builds today

| Mod | Kind | Build | What it puts in the game |
| --- | --- | --- | --- |
| **Ranges** | mixin bundle | `ranges/tools/build_native.py --bundle DIR` | `continents.rs` into `horizon-core` (`horizon_core::ranges_continents`, pub), `terrain.rs` into `horizon-world`, `flow.rs` into `horizon-client-render`, `glue.rs` into `horizon-client`'s `game` module; 24 injections (14 raw targets in worldgen and the far terrain, the rest catalog hooks). |
| **Big Skies** | mixin bundle + `[[crate]]` | `skies/tools/build_native.py --bundle DIR` | the mod's own code (`skies/mod/src`, unchanged) as the crate `horizon-skies` on a native SDK; `glue.rs` into `game`, `post.rs` into `horizon-client-render`; 15 catalog hooks plus a HEAD on `Renderer::render`. |
| **Horizon Wilds** | trait mod (`[api]`) | `horizon-wilds/tools/build.py` | a crate (`mod-wilds`) that implements `mod_api::Hooks` and `RenderHooks`; no injections, nothing in the game's source. |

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
| Sky and fog | none | its own sky and fog: the game's Clouds, Fog and Weather options off | none | (no shader pack is shipped: section 8. A player's own pack can read `mods[1].w == 1` to know Skies draws the sky.) |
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

The pack ships no shader pack (section 8). See `ranges-playtest-5/CHECKLIST.txt` (MODPACK) for where to see each
in game.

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
the game's threads)`); since 2026-11-29 none should (section 6).

The game's log keeps a mod's info and warning lines only under a target starting `horizon` (its logger,
`horizon-client-render/src/logging.rs`): the api crates (`mod-ranges`, `mod-big-skies`, `mod-wilds`) log under
`horizon_mod_ranges`, `horizon_mod_big_skies`, `horizon_mod_wilds` and `horizon_mod_watch`. Before that their lines,
the watch's too, never reached the log.

The playtest folder's `pack.cmd` switches each part off for a try (`pack.cmd skies|wilds|light|all off|on`), and
`play.cmd -RangesOnly` starts the Ranges-only build in `pending\` on the same world.

## 6. Ranges' reader never competes with worldgen

James's bisect (2026-11-28/29) put the freeze after joining on Big Skies with Ranges. Skies' climate grid reaches
14 km round the player, and the reader used to build every map tile its cells lay on: at the playtest's spawn the
eight tiles round the first, about 25 s with up to half the cores, from the moment of joining, beside the game's own
world generation. Now (`ranges/native/api/src/lib.rs`, `continents::read_only`):

- the reader **builds no tile and waits for none**. It reads only tiles the game has already built for its own
  terrain, found in a list each tile is put in once built (`World::built`), read without a lock. It **takes no lock
  worldgen holds** at low priority: a lowest-priority thread holding the tiles' table, which worldgen takes for every
  column, stalled every worldgen thread whenever it was put aside (seen in the first proof runs). The map of a seed
  is looked up once, at normal priority;
- what lies on a tile not built yet is left unread: a grid's cell None (Skies keeps the biomes' climate there), the
  senses not yet. Both are asked again 5 s on. A read that met an unbuilt tile is thrown away, and the reader's thread
  starts afresh so none of it stays in its caches;
- it runs at `THREAD_PRIORITY_LOWEST`, on one thread, from the first ask (nothing on the join path).

Proof, off the game (`ranges/tools/preview/tests/reader.rs`, release, 16 threads, seed 20261112, spawn 48 112):
worldgen builds the first tile and 2401 chunks round spawn (every column read), the join waiting for the nearest 49,
while a reader asks for the senses, the climate grid and the floors grid every 250 ms. Each run is a process of its
own; three of each:

| reader | join | all chunks | worldgen's own CPU | tiles built | reader's CPU | first answer |
| --- | --- | --- | --- | --- | --- | --- |
| off | 2.60-2.76 s | 2.91-3.08 s | 6.97-7.02 s | 1 | | |
| on (read only) | 2.58-2.92 s | 2.88-3.23 s | 6.73-7.25 s | 1 | about 1 s | 3.8-4.3 s |
| the old reader | 2.64 s | 2.92 s | | 9 | 29 s | 30 s |

The read-only reader builds nothing and leaves the join, worldgen's throughput and worldgen's own work as they are
(within the machine's noise); its first answer comes about a second after the first tile is built. At spawn 36 of the
climate grid's 148 cells within reach are read (those on the first tile); the rest stay the biomes' until the game
builds their tiles. The test fails if the reader builds a tile, slows the join by over 15 %, or worldgen's columns a
second fall by over 15 %, or worldgen's own CPU time rises by over 10 %.

## 7. Sound, rivers and foam (Horizon Wilds, 2026-11-29)

- **Loudness.** The setting is kept as `sound` (a new key: the old `volume` isn't read) and scaled by 0.4
  (`soundscape::SOUND_SCALE`): the new 50 % default is the old 20 %, about 10 dB under the old default of 70 %. The
  test `the_default_plays_as_the_old_twenty_percent` checks it and prints where a woodland, a waterfall and a gale
  land (-36.5, -36.9 and -27.1 dBFS). A native mod's settings page has buttons only (the pinned engine's
  `native_rows`), so it has two buttons, "Volume: 50%   +" (the setting on its label) and "Volume   -", a tenth a click, and no slider; the game's own Ambient slider (Music
  & Sounds) turns the wilds down too.
- **Heat haze** is off for now: never drawn, no setting. Its shader stays for when it returns.
- **Every stream heard, by its size** (James, 2026-12-05: every river sounded like "water from a fountain flowing
  into a pond"). Ranges' streams round the player (the 8 nearest channels) go by width and current
  (`rivers::stream_voices`), each in a recording of its own: small streams babble (a creek), rivers rush (a mid-size
  river), big ones roar (rapids) with the rush 6 dB under the roar for its body. The crossings follow the widths
  Ranges' rivers are (James's seed 20261112, by length along the network, `ranges-preview river-sound`: p50 3.8 wide,
  p75 5.1, p90 6.6, p99 9.5, none over 11.3; heard by their currents p50 3.75, p75 5.3, p85 6.2, p90 6.8, max 13.2):
  the beds cross at equal power from 3.4 to 4.6 (babble to rush) and from 4.7 to 6.15 (rush to roar), so 15% of the
  network roars in full and 15% more blends rush and roar (`rivers::RUSH`, `ROAR`). A fast river
  is heard as a wider one (`rivers::gorge`: Ranges' current is its slope as much as its size), up to a third again
  from 0.8 to 2 blocks a second for a river 4 to 6 wide and over (a brook, Ranges' fastest water, keeps its babble),
  a tenth less when it barely moves: a steep 6 to 8 block river in a gorge roars where a lowland one rushes more.
  Each is the louder the wider and the faster, heard from its bank (a brook over a few blocks, a big river far off),
  duller the further off and the slower it runs. A river wider than a brook near mutes the block scan's brook and the
  shore's lapping.
- **Falls by their drop** (James, playtest of 3137861: nothing heard at `go.cmd rs-bigfall`, the seed's tallest fall,
  16 blocks, from 15 blocks off: the map's fall came in at 0.06 under a fast stream at its foot, and the game's own
  falling water went unheard wherever the map was read). Every fall is heard by its drop and width
  (`rivers::fall_heard`): the seed's tallest loud and plain to 30 blocks (0.65 there) and heard to 60, a cascade's
  5-block step a splash at hand. The seed's falls (`ranges-preview river-sound`: 2,760 of 4 blocks or more) are
  mostly steps, half 5 or under, 17% 6 or more, under 1% 8 or more, 9 of 10 or more; the big waterfall's bed comes in
  from 5.5 blocks and is full from 9 (`rivers::BIG_FALL`), so every fall the map tells (10 or more) is big and a
  6-block step keeps the falls' own splash; a wide low one is big too (4 to 10 blocks wide, dropping 3 to 6). The
  falls' near bed plays for a fall close by (`rivers::Fall::close`) as well as a loud one. The map tells the falls of
  10 blocks or more, out of sight; the game's own falling water tells every fall of 3 or more close by, Ranges' world
  or vanilla (`rivers::block_fall`: as tall as its tallest column of running water falling under running water,
  `ChunkInfo::drop_tallest`, as wide as its water over that); the louder is heard, from where it is.
- **Rivers without Ranges.** Without Ranges' map (a vanilla world) the blocks round the player show the streams (`rivers::block_streams`): water at least three times as
  long as it is wide is a river, standing source blocks or running, heard by how wide it is across on Ranges' scale
  (`rivers::vanilla_heard`: 2 blocks babble, 6 rush with the roar coming in, 9 roar over the rush, 12 and over
  roar in full); running water that isn't is a trickle;
  a pond, a lake or the sea is no stream; never on a beach or the ocean, whose sound James kept.
- **Foam.** Ranges' senses carry the water's flow round the place (`Senses::flow`: a 4-block lattice 84 blocks
  across, each stream point's current and roughness: how fast its surface falls downstream and how fast it runs).
  Wilds draws three more mote kinds in the motes' one batch, lying flat on the water and stretched along their
  heading: foam flecks drifting at the local current, more where the water runs rough; white water spreading from the
  foot of the map's nearest fall (by its drop), and spray off it; and surf lines along a shore, washing in and
  brightening as each wave breaks, more on a cliffed coast and in a wind. Up to 640 in all, within 28 blocks, fading
  out from 21 and in the fog.
- **The desert and the savanna** (James: "the grasshopper audio for the savannah ... is awful, grating, plays
  endlessly in a short loop"). It was the cicadas bed (43 s, a hard buzz pulsing 3 to 7 times a second), at full all
  day on the savanna and a quarter in the desert, with the crickets' chorus at night. Now each has its own cast
  (`Birdsong::Desert`, `Birdsong::Savanna`, Badlands as the desert), from the CC0 previews downloaded 2026-11-29:
  - desert: its still air (`desert_still`, 60 s), sand hissing on the wind (`sand_hiss`, 56 s), a hawk or a crow far
    off every two to eight minutes, a few birds at first light, no cicadas, a cricket's chirp every half minute or so
    at night;
  - savanna: wind through its dry grass (`savanna_grass`, 60 s), its day (`savanna_day`, 66 s, a Kruger watering
    hole), its dusk and dawn (`savanna_dusk`, 52 s, Tarangire at first light); hornbills, guineafowl, spurfowl and
    weavers each on its own time; cicadas in bursts of about 5 s with gaps; at night crickets' chirps, a katydid,
    and every few minutes a whole night on the Serengeti far off.
  - Insects anywhere are now bursts with random gaps, pitch, gain, direction and distance; only the temperate
    night's crickets stay a chorus (a 50 s bed). The open country's birds (a 31 s bed, heard to repeat) and the
    harbour's gulls (24 s) are calls now. Beds with voices are all 45 s or more (test
    `no_bed_with_voices_repeats_within_45_seconds`); the shorter beds left are noise with nothing to hear come round
    (falls, springs, mud pots, the geyser, the blizzard, a mountain stream) and the taiga's near-empty room tone, each
    as long as its recording goes. Longer recordings of falls near (25 s), a hot spring's hiss (30 s) and mud pots
    (13 s) would be welcome.
  - Loudness (`insects_come_in_bursts_and_the_dry_country_sounds_apart`, at full): over the same breeze, the
    desert's own sound is 0.0088 rms against the savanna's 0.0192 (-7 dB); cicadas 5 bursts in 150 s, quiet 68 % of
    the time; the desert's crickets at night 0.0025 against the open country's chorus 0.0057. Every layer of the
    balance test is within 4 dB of the level it had.

## 8. No shader pack: Natural Lighting deprecated (2026-12-01)

James: "forget natural light, lets deprecate it from the project. The visuals should stand without shaders and we'll
leave using shaders up the user." So the pack ships **no shader pack**: Ranges, Big Skies and Horizon Wilds must look
right on the game's own lighting, and any shader pack is the player's own choice.

- Natural Lighting and its off-game harness are moved to `deprecated/natural-lighting` and
  `deprecated/natural-lighting-dev` (kept for reference: nothing builds, ships or installs them; `deprecated/README.md`).
  Their last state and measures (the streaks, the flashing, the leaves, commit 66e18cc) are in this section's history.
- The playtest folder no longer has it (`home/shaderpacks/natural-lighting` removed, `pickedShaderPack:` empty,
  `pack.cmd light` gone, CHECKLIST MP15 gone).

**A player's own shader pack** still works with the mods. What is known of how they sit together (the pinned
engine's order in a frame, `horizon-client-render/src/gfx.rs`):

- **Big Skies' sky** is a mod post pass over the world (`skies/native/post.rs`); a shader pack's post-processing then
  takes Skies' picture in place of the world's. So the pack's own post-processing (its bloom, its grade) runs over
  Skies' sky, and a pack that draws its own sky or fog would draw over the game's (off with Skies) rather than
  Skies'. Skies tells packs what the sky lets through, through the game's `render.set-lighting` (`frame.mods[0]`
  the sun's light through the clouds here and its colour, `[1]` the sky's colour at the horizon and 1 (Skies is
  here), `[2]` the sky's colour overhead): kept, as any pack may read it.
- **Horizon Wilds** draws after it all (`world_drawn`: after the world, the mods' post passes and a pack's
  post-processing, before the hand and the HUD). Its plants and motes are not touched by a pack's post-processing
  (no bloom or grade on them), but the plants take their light from the ground they stand on as the picture shows it
  (`light.wgsl`), so they follow a pack's shadows and colours. Wilds gives packs the wind and the wetness
  (`frame.mods[4]`, `[5]`): kept.
- **Ranges** is terrain only: any pack shades it as it shades vanilla's.

Nothing in Big Skies or Wilds existed only for Natural Lighting: the lighting hand-over (`render.set-lighting`,
`frame.mods`) is the game's own interface for any pack, so it stays; only its comments named Natural Lighting.

## 9. The freeze on a new world: Big Skies' climate answer on the server thread (2026-12-01)

James's run of cf01fdc still froze, but only while a **new** world first generated with Big Skies on (Skies off at
the start and turned on later was fine). The log: the game's loop held from about a minute after the join, the
server thread not answering for 10 s (`smoothed tick 230.2 ms`).

**The cause.** Big Skies' window asks the world for its climate 5 s after the join and every 2.5 minutes: a grid of
48 x 48 points 2 km apart (98 km a side), each the biome at sea level from the world's generator. Its server half
answered that on the server thread in one call (`terrain.noise_biomes`), and on a Continents world a biome is
Ranges' map: each point on a map tile not built yet built that tile (16 km a side, about 3.5 s each), there and then.
A new world has one tile, so the first answer built some 49 of them one after another, all on the server thread.
(Turned on later, most of the grid's tiles had been built by then by the far decoration, and the rest were few.)

**The fix** (skies/native/glue.rs, ranges/native/continents/mod.rs, glue.rs and api):
- the server half reads each point through Ranges' `read_built` (set by Big Skies' `[api]` at start, as a function
  in the glue's `READ_BUILT`): on a Continents world a point is read only if every tile within 1024 blocks of it is
  built, and then reading only (`World::read_if_built`, `read_only_in`): **no tile is ever built on the server thread,
  none waited for**. A point on an unbuilt tile is left unread (the sky keeps the biomes' climate there);
- the points are read a slice each level tick, 400 us of it (`CLIMATE_BUDGET`), not all in one tick;
- the window asks again in 30 s while some cells were unread (else 2.5 minutes), and gives the answer 2 minutes.
Any other world (vanilla, or the game without Ranges) is read as before, a slice a tick.

**Proof** (`python tools/build_modpack.py --server-tick`, tools/modpack/probe/server_tick.rs, the game's own
generator in the stage, seed 20261112, spawn 56 102): the server builds the first tile; 14 threads generate the 2401
chunks round spawn; the server thread ticks at 20 a second for 60 s and from tick 100 serves the climate read as
the glue did (`old`) and does (`new`), or not at all (`off`). Each a process of its own:

| Big Skies' server half | Skies' work a tick | ticks over 50 ms | tiles built | worldgen's 2401 chunks |
| --- | --- | --- | --- | --- |
| off | max 0.04 ms | 0 | 1 | 2.82 s |
| old | one tick still running after 60 s (19 tiles built in it so far) | the server stopped | 19 by 60 s | 2401 done |
| new | mean 0.02 ms, p99 0.75 ms, max 3.8 ms | 0 | 1 | 3.26 s |

New: the answer comes 6 s after the join with the 36 cells on the built tile, asked again every 30 s. A single
point on a built tile can take up to 3.8 ms (one tick once in the minute: the server thread's caches of the map
cold); the budget can't split a point.

## 10. Flying, and the place held steady (Horizon Wilds, 2026-12-01)

James: flying in creative, the sound changed too often as biomes passed under him. Now (horizon-wilds/mod/api/src
flight.rs, synth.rs):

- **Flying** is real flight only (James, 2026-12-03: it came on running and jumping down a hillside): an elytra's
  glide or creative (spectator) flight, never walking, sprinting, jumping, a fall, swimming, climbing or riding a
  minecart, boat or horse. In flight, it is high over the ground (over 28 blocks above the top of what is under the
  feet, as the scan read it) or fast (over 10 blocks a second); it goes off only below 20 blocks and 7 blocks a
  second (between, it stays as it was: no flicker), and eases in and out over 3 s. A move of over 32 blocks in a
  tick is a teleport, not a speed.
  - The mod API gives a client mod neither abilities nor pose for its own player (in single player the window's
    player is no `entity(id)`, and `client_entities` leaves it out), so: **an elytra** is read from the eyes'
    height over the feet (`client_state().eye_position`: 0.4 in the glider's pose, as swimming and crawling, which
    are never 2 blocks over the ground); **creative flight** is a heuristic: more than 2 blocks over the ground with
    the vertical speed steady (changing under 0.03 blocks a tick per tick: gravity changes it 0.08) and slow (under
    0.5 a tick: a fall passes that within half a second) for 1.5 s. Riding (a boat, cart, horse, camel... found in
    `client_entities` under the feet, looked for twice a second while in the air) and a ladder, vine or scaffolding
    at the feet never count. Left over: slow falling from high up reads as flight.
- **The flying bed:** the air rushing past, the wind's own recording again, higher and louder with the speed (a
  little of it hovering), and the snow's hiss over it at speed (both CC0, already in the bank); 4.3 dB under a gale
  on a ridge at 40 blocks a second, 18 dB under slow. The place below fades with the height (gone at 96 blocks up)
  and is dulled under the rush even low down, its calls too.
- **Biomes:** the place heard is a vote of the land round about every half second (the player's column, twice, and
  eight points on a ring 24 blocks out, wider the higher up to 60), and a new winner must hold 4 s before it is
  heard; the place's amounts (birds, insects, frogs) then glide over 3 s, and the bird casts crossfade over 2 s as
  before. A small patch of another biome crossed changes nothing. A teleport or a new world is heard at once.

Tests (the preview, 41; since 2026-12-03 also: sprint-jumping down a slope, a 200-block fall, a boat, a cart and a
horse are never flight; creative flight and an elytra glide, a dive included, are): walking and sprinting are never
flying; high or fast is, eased; hovering at the edge never
flickers; a teleport is no speed; a patch crossed isn't heard, a new biome is after 4 s; the rush grows with the
speed and the woods below fade with the height (-2.7 dB low down, gone far above).

**A strong wind held down (2026-12-03).** James, holding the wind at 15 m/s: "the noise is a bit loud". The wind's
roar and ridge moan, the gusts through the trees and the dry country's sand and grass now ease down from a fresh
breeze (Wilds' wind 0.35, about 6 m/s) to 0.52 of their level by 0.85 (about 15 m/s) and on to a gale (`synth::strong`,
`gain::STRONG_FLOOR`); flying's rush and hiss take the same curve on the airspeed. Measured against before: a gale
-4.9 dB, a gale on a ridge -4.7 dB, about 11 m/s -2.2 dB, a light breeze and the woods' rustle unchanged; flying
fast -5.7 dB, hovering unchanged (test `a_strong_wind_is_held_down_and_a_breeze_left_alone`; the loudness table's
full-wind rows are now held against the generated levels times the floor).
