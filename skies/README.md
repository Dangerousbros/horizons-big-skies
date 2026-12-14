# Horizon Skies

Regional, dynamic weather for Horizon (the Rust rewrite of Minecraft: Java Edition 26.3), as a native mod for the official Nightly 2026-11-08 (`fdc87ae`). Part of Hydrology 1.0, and fine on its own. The weather is a real place on the map rather than
a switch for the whole world: storms, showers, fronts and overcast decks are born, grow, drift with the wind and die,
so you can stand in sunshine and watch a thunderstorm on the horizon, see its rain shaft and lightning, and hear it
grumble long before it arrives.

Everything is at real scale, one block to one metre: fair-weather cumulus a few hundred metres across with bases at
1 to 1.5 km, showers towering to 4 to 5 km, thunderstorms reaching 12 km with an anvil spread downwind, and fronts and
decks as broad layers. Cloud heights follow the weather (dry, clear days lift the bases; damp, rainy days lower them).

The weather moves at about three times the game clock's own pace (a Minecraft day is only twenty minutes), so a
storm seen building on the horizon in the morning arrives by evening, and a day sees the changes a real one would.

## What you get

- **A physical sky.** Rayleigh, Mie and ozone scattering over a curved planet, so blue noon, golden sunsets and violet
  twilight come from the air rather than a gradient. Distant terrain hazes into the sky, which suits Horizon's LOD.
  Moonlight follows the moon's phase; stars come out as the sky darkens.
- **Soft volumetric clouds.** These are ray-marched through a tiling Perlin–Worley noise volume, with self-shadowing and
  multiple scattering. The clouds have flat grey bases and bright billowing tops, and they cast shadows on the ground.
- **Weather that hangs together.** Each day has a character (clear, fair, showery, thundery, overcast or rainy), drawn
  from the day before. Night carries on the day's weather. Overcast and rainy days are grey from end to end. The wind
  backs and veers with the weather. A rainbow follows a shower if the sun is low behind you. Some weather is nearly
  always in view: even a clear day keeps a few cumulus on the horizon, cloud thins at night rather than vanishing,
  and a new world's first day is showery (without a thunderstorm). Deserts and badlands keep high, fair skies.
- **Each world its own weather.** Every world keeps its own sky. A singleplayer or LAN-hosted world keeps it in its own
  folder (`<world>/big_skies/sky.dat`), so it goes with the world's backups; a server elsewhere is kept in the mod's
  data folder (`worlds/<key>/`), and nothing is written to your saves for it. A new world starts with a fresh sky, and
  `/skies` changes stay in the world they were made in. Sky quality and vanilla weather sync are yours, kept in the
  mod's `settings` file, and apply everywhere. A server without Big Skies can't say which world it is, so all such
  servers share one sky.
- **Thunder that depends on distance.** Thunder is only heard within about 12 km of a storm. From far away it is a soft,
  low rumble. Close in it is louder and sharper, and directly under the storm you get the crack. The sound arrives
  after the flash at the speed of sound.
- **Morning valley fog.** On calm, damp mornings, fog pools in the valleys and lifts as the sun warms them.
- **The night sky.** Stars turn with the sky, and now and then a shooting star streaks across it. On about one clear
  night in four in cold lowlands (taiga, tundra, the frozen north; not a mountain's own cold) the northern lights hang
  low in the north: green curtains fading to violet, rays sliding along them, drifting and pulsing slowly.
- **Mist at waterfalls.** Wherever water comes down 10 blocks or more, straight through the air or cascading steeply
  from ledge to ledge, spray rises at its foot: a wisp for a ten-block trickle, a cloud billowing up the fall for a
  wide one forty blocks high. With the sun behind you, a spray rainbow shows in it, at 42°
  round the shadow of your head. Splashes, mist puffs and bubbles rise from the pool too. The mod finds the falls in the world's
  own blocks, about 140 blocks round you, so vanilla's falls count, and so do falls you build or a generator makes.
- **Clouds that suit the land.** The mod asks the world's generator for the biomes 50 km round (the engine's
  `world.read-climate`), and their temperature and rainfall decide what forms over them: jungles, swamps and the sea
  breed showers and thunderstorms, deserts and savannas keep high, fair skies, and cold country and the sea take grey
  decks. Thunderstorms need warm air.
- **Snow on the peaks, rain in the valleys.** The freezing level follows the air under it (low over cold land, high
  over warm, higher on a sultry day and lower behind a front, lower at night). Above it a shower's shaft is snow,
  whiter, softer and slower, leaning further in the wind, melting into rain through the 150 m below, so one storm
  snows on the summits and rains in the valleys. Near you, it snows above the freezing level and where snow lies;
  where vanilla would rain instead, the mod keeps vanilla's weather clear and draws the snow itself.
  `/skies` says where the snow line is.
- **Rain and snow** near you, falling in real time however fast the weather runs.

## Install

Install **Big Skies** from the Horizon launcher's Mods page (the **Horizon** list beside Modrinth), or download
`big_skies.hnmod` from the release, drop it in the instance's `horizon-native-mods/` folder and build. The launcher
compiles it into your game; you need nothing else. It needs Nightly 2026-11-08 (`fdc87ae`). The root
[README](../README.md) has the steps.

There is nothing to set by hand: while the sky draws, the mod turns the game's own **Clouds**, **Fog** and
**Weather** off, and turns them back on when the sky stops (below). It draws its own rain and snow nearby (straight
streaks fixed in the world, slanted with the wind, and none under a roof, leaves or a cave's ceiling: it reads the
motion-blocking heightmap round you, as vanilla's rain does), and vanilla's rain sounds still play.

Turn **LOD Distance** up to at least 512 so the terrain reaches the haze.

## Commands

`/skies` shows the forecast: today and tomorrow, what is overhead, the wind, and the systems nearby. The chat suggests
the sub-commands below as you type, as it does for vanilla's commands.

| Command | What it does |
| --- | --- |
| `/skies storm [cell\|cluster\|line\|pulse] [km\|here]` | Brings a thunderstorm, by default 16 km upwind: one great cell, a cluster of towers, a squall line or a lone pulse storm (any of them if you leave it out). `shower`, `front`, `overcast` and `fair` work the same way. |
| `/skies clear` | Clears the sky and holds it clear. |
| `/skies weather auto\|clear\|fair\|showery\|thundery\|overcast\|rainy` | Holds a kind of day, or `auto` lets the days run on. |
| `/skies wind auto\|<from> [m/s]` | Holds the wind, e.g. `/skies wind w 10`. `<from>` is n, e, s, w or degrees. |
| `/skies speed <x>` | Runs the weather faster (up to 60×) or slower, as a timelapse; 1 is the usual pace (about three times the clock's). |
| `/skies dawn` | Jumps to just before a foggy dawn, to watch the fog lift. |
| `/skies fog` | Makes the coming morning foggy. |
| `/skies aurora` | Brings the northern lights tonight, wherever you are. |
| `/skies rainbow` | Shows a rainbow, if the sun is out and low behind you. |
| `/skies falls` | Lists the waterfalls the mod has found near you. |
| `/skies bolt [m]` | Strikes lightning where you look (default 2,000 m), with its thunder. |
| `/skies sync on\|off` | Sets whether vanilla rain follows the sky overhead (default on). |
| `/skies quality low\|medium\|high` | Sets the number of cloud steps (default medium). |
| `/skies on\|off\|reset` | Pauses the mod, resumes it, or starts a fresh sky for this world. |

## Performance

The whole sky costs about 2 ms of GPU time at 1440p on the development machine. It renders at half resolution in
a checkerboard and is joined with a depth-aware filter. The weather simulation stays inside the per-tick budget.

## Building

The project has three parts:

- `mod/src`: the weather simulation (Rust, built to WebAssembly);
- `mod/shaders/skies.wgsl`: the sky;
- `tools/build.py`: packages `dist/skies` and installs it;
- `native/` and `tools/build_native.py`: the native build (below).

## On native Horizon

Upstream Horizon (horizon-rust/horizon) has no WebAssembly mods; its mods are native, compiled into the game by its
launcher. `python skies\tools\build_native.py` packages Skies as one, `dist\big_skies.hnmod`, the way Orbital Laser
does: the mod's code unchanged on a native build of the mod SDK (`native/engine/horizon_sdk.rs`), driven by glue
(`native/glue.rs`) through Horizon's native hooks, with the fork's post pass rebuilt on Horizon's render hooks
(`native/post.rs`). The glue's server half keeps vanilla's weather in step (the world's host only), reads the snow
round the player, and answers the climate from the world's generator.

The bundle is pinned to one upstream commit (`HORIZON` in `build_native.py`: Nightly 2026-11-08, `fdc87ae`, built
and played there), since it reads the game's own internals for the climate. Install it from the launcher's Mods page; native mods are not sandboxed, so trusting and building one is your decision.
It brings the weather only. With Ranges installed it also reads the land (climate and valley floors), and Horizon Wilds
reads its wind; on its own it works with the game's own terrain.

On the native build there is nothing to set by hand: while the sky draws, the mod turns the game's own clouds, fog and
weather off (in `options.txt` and `horizon-graphics.txt`), and it turns them back on when the sky stops (`/skies off`,
the Nether or the End, the mod turned off). A file in the mod's data folder (`vanilla-sky.txt`) remembers that it did,
so they come back after a crash too. Vanilla's rain that the sky sets lasts two minutes at a time, renewed while the
sky runs, so the world's own weather returns soon after the mod stops. Turn **LOD Distance** up to at least 512.

## Credits

See [NOTICE](NOTICE). The techniques come from published work by Sébastien Hillaire, Christian Schüler, Andrew
Schneider and Nathan Vos, and Magnus Wrenninge, among others. The code is written afresh.

The native build's method, and the glue, native SDK and post pass it starts from, are from Orbital Laser
(github.com/Stink-O/orbital-laser, MIT License, Copyright (c) 2026 Stink-O).
