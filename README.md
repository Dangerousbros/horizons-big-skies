# Hydrology 1.0

Big country, living water and real weather for [Horizon](https://github.com/horizon-rust/horizon), the Rust
rewrite of Minecraft: Java Edition 26.3.

Hydrology is three native mods that were made to be played together. **Each one also works alone.**

| Mod | What it does | Folder |
|---|---|---|
| **Ranges** | New terrain for new worlds: great continents in open sea, long mountain ranges, rivers that run from source to sea, lakes, waterfalls, fjords and beaches, glaciers, geysers and hot springs, and fantasy caves (copper caves with slag streams and steam vents, crystal, mushroom, ice, desert, and deep lush caves with axolotl pools and sniffers) | [`ranges/`](ranges/README.md) |
| **Big Skies** | Weather as a place on the map: storms you watch arrive from kilometres away, showers and fronts, a physical sky with volumetric clouds, valley fog, thunder that depends on distance, rainbows and the northern lights | [`skies/`](skies/README.md) |
| **Horizon Wilds** | Ambience: recorded wind, water, birds, insects and cave sounds that follow where you stand; grass and ferns that bend in the wind; drifting pollen and fireflies; waves on the shore; shells and starfish on beaches; molten slag and bursting steam vents in the copper caves | [`horizon-wilds/`](horizon-wilds/README.md) |

Together they share what they know: the weather reads the land (storms form over wet country, snow settles on peaks),
and Wilds reads both (the wind that bends the grass is the sky's wind, a river sounds as wide as it is). How they fit
is in [docs/modpack-synergy.md](docs/modpack-synergy.md).

**Vanilla blocks only.** No new blocks, items or mobs, and almost nothing that changes how survival plays. Everything
Hydrology adds to a world is made of the game's own blocks, and everything Wilds adds (plants, motes, shells, waves,
sound) is drawn or played on your own client. Vanilla worlds are left exactly as they were. It needs no shader pack.

> **Minecraft Java Edition 26.4 (Fabric):** Hydrology 1.0.0 is also out for Java, and the Java version is now the
> main one. Its source and build are in [`java/`](java/README.md); what it needs and where it differs from this
> Horizon version are in [docs/release-notes-java-1.0.md](docs/release-notes-java-1.0.md).

One small, deliberate gameplay addition: in Ranges worlds, now and then a **sniffer** (vanilla's own mob) spawns on the
mossy floors of the deep lush caves, at most two within 96 blocks. Vanilla sniffers never spawn on their own; nothing
else about them changes.

## Requirements

- **Horizon Nightly 2026-11-08, commit `fdc87ae`.** Nothing else. The mods are built against that exact version,
  so a newer Nightly makes the launcher ask you to "Build anyway", which may or may not work.
- The Horizon launcher, and your own copy of Minecraft: Java Edition (the launcher uses it; Hydrology contains none of
  Mojang's files).
- Windows. This is the only system it has been built and played on.
- A GPU that runs Horizon. Big Skies costs about 2 ms a frame at 1440p on the machine it was made on, with a
  low setting for weaker ones (below).

## Install

Horizon's mods are source code that the launcher compiles into your own game, so the first install takes a few
minutes and asks you to trust the mods (native mods are not sandboxed; they are all MIT-licensed and open here).
You need no Rust or other tools of your own.

1. Open the Horizon launcher and an instance on **Nightly 2026-11-08 (`fdc87ae`)**.
2. Go to **Mods**, choose the **Horizon** list beside Modrinth, and install **Ranges**, **Big Skies** and
   **Horizon Wilds** (once they are listed there). Install one, two or all three.
3. Choose **I trust these mods: build**, wait for the build, then **Play**.

Not listed yet, or you want a specific version? Download `ranges.hnmod`, `big_skies.hnmod` and `wilds.hnmod` from the
[Horizon native 1.0.0 release](https://github.com/Dangerousbros/horizons-big-skies/releases/tag/v1.0.0), open the instance's Mods page,
choose **Open folder** for native mods, drop the files in `horizon-native-mods/`, and build.

To remove one, take its file out of that folder (or remove it from the Mods page) and build again.

## Make a Ranges world

1. Turn **Ranges** on in **Options > Mods** (it is on after install).
2. **Singleplayer > Create New World**, leave the world type on **Default**, and create it.

While Ranges is on, a new world of the Default type becomes a Ranges world. Horizon's Create World list is closed to
mods, so Ranges has no type of its own: Superflat, Large Biomes, Amplified and Single Biome still give vanilla
terrain, and so does Default with Ranges switched off. `/ranges status` says which kind of world you are in.

- **New worlds only.** A world keeps the terrain it was made with. An old world will not change, and chunks that were
  already saved never change.
- The map is made in tiles, about 16 km across. Between tiles there is open sea, so flying a long way shows the sea
  at every tile edge.
- The first sight of a new area can take a few seconds while its tile is generated.

## Recommended settings

Big Skies draws its own sky, clouds, fog and rain, so it turns the game's own Clouds, Fog and Weather options off
while the sky is drawing, and turns them back on when it stops (when you turn Big Skies off, or leave the overworld).
You don't need to set them. One side effect: if you keep vanilla clouds off on purpose, you get them back when Big
Skies stops.

- **LOD Distance: 512 or more**, so the far terrain reaches the haze. Lower it if the game runs slowly.

**Each world keeps its own weather.** Big Skies saves a singleplayer or LAN-hosted world's sky in that world's folder
(`<world>/big_skies/sky.dat`), so it goes with the world's backups. For a server elsewhere it keeps the sky in its own
data folder (`worlds/<key>/`) and writes nothing to your saves. A new world starts with a fresh sky, and `/skies`
changes stay in the world where you made them. Sky quality and vanilla weather sync are your own settings and apply
everywhere.

Other settings are in **Options > Mods**, one page per mod: Big Skies (weather, wind, speed, vanilla weather sync,
sky quality), Horizon Wilds (sound volume, motes, undergrowth, reach, wind in plants, beach finds). If Big Skies is
slow on your machine, set **Sky quality: Low** (or `/skies quality low`).

### Commands

| Command | What it does |
|---|---|
| `/skies`, `/skies status` | The forecast: today and tomorrow, what is overhead, the wind, the snow line |
| `/skies on\|off`, `/skies falls` | Pause or resume Big Skies; list waterfalls nearby |
| `/skies quality low\|medium\|high` | Sky cost |
| `/wilds on\|off`, `/wilds sound 0-100` | Wilds on and off; its volume |
| `/wilds motes\|undergrowth 0-200`, `/wilds beach on\|off` | How much life is drawn |
| `/ranges`, `/ranges status` | Which kind of world this is |

Every command completes as you type, and each is also a button under Options > Mods where that makes sense.

### Admin commands

These change the world's weather, wind or clock for everyone in it, so they need **operator level 2** (in a
singleplayer world, cheats must be on; with cheats off they are refused). Everything in the table above is open to
everyone, except as noted. The same settings are buttons under Options > Mods for operators.

- `/skies weather auto|clear|fair|showery|thundery|overcast|rainy` holds a kind of day, `/skies clear` clears the sky
  and holds it;
- `/skies wind auto|<from> [m/s]` holds the wind; `/skies speed <x>` runs the weather faster or slower;
- `/skies storm [form] [km]` (also `shower`, `front`, `overcast`, `fair`) brings that weather to you;
- `/skies dawn` sets the clock to a foggy dawn; `/skies fog`, `/skies aurora`, `/skies rainbow` bring those on;
- `/skies bolt [m]` strikes lightning where you look;
- `/skies sync on|off` sets whether vanilla's weather follows the sky; `/skies reset` makes a fresh sky.

`/ranges river <x y z>` (which river a block drains to) and `/wilds waves status` only print, and are open to everyone.

## Known issues

Hydrology 1.0 is the first release. These are known:

- **Multiplayer has no shared sky.** Each player runs their own sky and weather and hears their own birds, so two
  players can see different weather. Treat Hydrology as a singleplayer pack for now. (Ranges terrain is made by the
  server and is the same for everyone.) Servers without Big Skies all share one sky on your side.
- **A house dug more than about 20 blocks into a mountain still sounds like a cave.** Under trees, or in a house
  nearer the open, you keep the surface sounds.
- **New terrain only in new worlds.** See above.
- **Ranges tiles take seconds to generate** the first time you go somewhere. Rivers in the far terrain are drawn dry
  from a distance, and the far terrain shows none of the small plants or undercuts.
- **A one-sided rock wall can stand beside small streams in layered dry country.** One candidate is at 5332 4936 on
  seed 20261112 (unconfirmed).
- **Gravel can hang at cave roofs**, as in vanilla. About one copper cave in 25 has no chamber.
- **Wilds' waves, plant wind and many new cave sounds were tuned mostly on test scenes**, and some were never seen
  or heard in the real game. If a sound is too loud, set `/wilds sound 0-100` lower and tell us.
- **Wilds keeps its sound bank in memory**, about 200 MB, once sound is on.
- **No echo yet on the game's own sounds** (footsteps, mobs) in caves; Wilds' own sounds do echo.
- **Nether and End** are the game's own, with Big Skies resting and Wilds nearly silent (it draws no water there). They have not been tested
  much with the mods on.
- **Heat haze is off on purpose**: the desert gets dust, not shimmer.
- **Environment variables named `RANGES_*`** (for example `RANGES_CAVES`, `RANGES_GROUND`) change terrain for the
  whole process if one is left set. They are for testing; unset them if a world looks broken.
- **Not yet seen in game:** the sky on, then off, then the Nether and back; birds going quiet when you walk into a cave
  from a pit; village streets and springs by streams after the water-height fix (checked by test, not by eye).
- A Nightly other than `fdc87ae` is not supported.

Please report problems at <https://github.com/Dangerousbros/horizons-big-skies/issues>.

## Building from source

You do not need to. If you want to: each mod builds its own `.hnmod` (a zip of its source for the launcher).
Run `cargo horizon-mod check <file>` on the result, which runs the same checks Horizon's registry does.

```powershell
python ranges/tools/build_native.py     # ranges/dist/ranges.hnmod
python skies/tools/build_native.py      # skies/dist/big_skies.hnmod
python horizon-wilds/tools/build.py     # horizon-wilds/dist/wilds.hnmod
```

Developer notes are in [docs/](docs/) and each mod's folder. The record of the older fork-based pack this started as
is in [docs/history.md](docs/history.md).

## Credits and licence

By James Vickers, under the MIT licence ([LICENSE](LICENSE)). The Wilds sounds are 138 CC0 field recordings, credited
file by file in
[`horizon-wilds/mod/api/data/sounds/NOTICE.md`](horizon-wilds/mod/api/data/sounds/NOTICE.md). Libraries, the sky's
published techniques and the other third-party notices are in [NOTICES.md](NOTICES.md). Horizon is by Ludovic Marie
and the Horizon contributors (MIT). Hydrology is unofficial and not affiliated with Mojang or Microsoft; Minecraft is
a trademark of Mojang Synergies AB.

**AI disclosure.** The code, tools and documentation in Hydrology were written with Claude (Anthropic), directed, tested and played by James Vickers. The project welcomes AI-assisted contributions.
