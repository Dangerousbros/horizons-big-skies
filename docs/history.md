# History: the fork-era "Horizons: Big Skies" (moved out of the root README, 2026-12-14)

This is the root `README.md` and `NOTICES.md` as they stood before the Hydrology 1.0 release, kept as a record. They
describe an older, five-piece pack built on Stink-O's Horizon fork with engine patches; that pack is not the release.
The release is three native mods (Ranges, Big Skies, Horizon Wilds) on the official Horizon Nightly `fdc87ae`: see
the root `README.md`. Rivers, Aurora and the engine patches are not part of it.

---

## Old README.md

# Horizons: Big Skies

Big weather over big terrain for [Horizon](https://github.com/horizon-rust/horizon), the Rust rewrite of
Minecraft: Java Edition 26.3, built from Stink-O's mod-API fork plus the patches in `engine/patches`. A modpack of five
pieces, started together from one launcher, each of which works on its own and turns on or off by itself:

| Piece | Folder | What it does | Turn it off |
|---|---|---|---|
| **Horizon Skies** | `skies/` | Regional weather: a physical sky, volumetric clouds, storms you can watch arrive from kilometres away, fronts, showers, valley fog, distance-aware thunder, mist and spray rainbows at waterfalls; clouds that suit the biomes under them, snow on the peaks and rain in the valleys | `skies=off` in `settings.txt` (`play.cmd noskies` for one start) |
| **Horizon Ranges** | `ranges/` | Big terrain for new worlds: landforms 4x wider, long mountain ranges, summits around y 300, great rivers in deep valleys. Or **Continents** (`terrain=continents`): great continents in an open ocean, made rivers first, with rivers, lakes and waterfalls that run with water | `terrain=vanilla` in `settings.txt` (`play.cmd World vanilla`; new worlds only) |
| **Horizon Rivers** | `rivers/` | Rivers that run: boats and swimmers drift downstream (toward the sea in Ranges and vanilla worlds, at each river's own speed and over the falls in Continents), and river water is drawn flowing downstream | `rivers=off` in `settings.txt` (`play.cmd norivers` for one start) |
| **Smooth far terrain** | `engine/` | The far view drawn as smooth, shaded slopes instead of block columns | `farTerrain:blocky` in the game home's `horizon-graphics.txt` |
| **Aurora** | `engine/` | The game's own shader, built into the engine: soft sun and moon shadows, smooth torchlight, water with waves, reflections and caustics, sunrays and a soft bloom. Like a normal shader on its own; with Skies on, its light follows Skies' clouds and its water reflects Skies' sky | `aurora=off` in `settings.txt` (`play.cmd noaurora` for one start); `aurora_quality=low`, `medium` or `high` |

**On plain Horizon** (Nightly 2026-11-08 and later, no fork): Skies builds as a native mod (`skies/tools/build_native.py`). No shader
pack is shipped: Natural Lighting, the standalone shader-pack form of Aurora, is deprecated (`deprecated/`, kept for reference); a
player's own shader pack is their choice (docs/modpack-synergy.md, section 8). The rest of the pack still needs the fork for now.

![Ranges seen from y 320](ranges/preview.png)

## Play

Once it is built (see [First-time setup](#first-time-setup)), double-click `play.cmd`. The first time it makes a
world called **Ranges** with a random seed; after that it opens the same world. Keep the game closed while a world is
being made. New worlds open in Creative mode.

```
play.cmd                       the world in settings.txt (Ranges)
play.cmd Alps                  another world, made with Ranges terrain if it does not exist
play.cmd Plains vanilla        a new world with vanilla terrain
play.cmd Isles continents      a new world of continents, rivers and waterfalls
play.cmd Alps seed 12345       ...made with seed 12345
play.cmd noaurora              this start without Aurora (aurora turns it on)
play.cmd noskies norivers      this start without Skies or Rivers (skies, rivers turn them on)
```

Words can go in any order; a world named like one of them (`ranges`, `continents`, `vanilla`, `seed`, `skies`,
`noskies`, `rivers`, `norivers`, `aurora`, `noaurora`) can only be chosen in `settings.txt`. `settings.txt` holds the
defaults: the world, the terrain for new worlds, Skies, Rivers and Aurora on or off (and Aurora's quality), and
optionally a seed for new worlds. A world keeps the terrain it was made with. Turning Skies off brings vanilla's clouds, fog and weather back,
and turning it on hides them again.

In game: `/skies` shows the forecast (`/skies storm`, `/skies front`, `/skies dawn`, `/skies speed 10`; all commands
are in `skies/README.md`); `/rivers` gives the current where you are (`/rivers off`, `/rivers strength 2`). Find
mountains with `/locate biome minecraft:jagged_peaks` (or `stony_peaks`,
`snowy_slopes`, `frozen_peaks`).

### From the Horizon launcher

Run `add-to-launcher.cmd` once (after `tools\build.cmd`). It adds an instance called **Big Skies** to the Horizon
launcher: pick it in the sidebar and press Play. It plays the same game as `play.cmd`, with `settings.txt` deciding
what's on: Play opens the `settings.txt` world (made the first time with its terrain), and a world or server picked on
the launcher's own pages opens that one instead. Your other Horizon instances and the launcher's selected version are
left as they were.

How: the launcher plays only versions it installed, or a game program you import yourself (`import-build`). The script
imports `bin\launcher\horizon-client.exe`, a small starter built here (`launcher/`), as a version of its own on your
installed Nightly's game files, and keeps the Big Skies instance on it. When the launcher starts it, the starter gets
the instance's folder ready as `play.cmd` gets its home ready, then runs the game in `bin\`. Nothing signed it, so the
launcher asks you to trust it; the script says yes for you (`--trust-unsigned`), which is why it is yours to run.
Rebuilding the game doesn't need the script again; rebuilding the starter (a change in `launcher/`) or moving this
folder does. The instance's folder, `%APPDATA%\horizon\instances\big-skies`, is a game home of its own: worlds made
with `play.cmd` (in `%APPDATA%\horizon-skies\saves`) can be copied into its `saves\` with the game closed.

## Status

A hobby project, tested on one Windows 11 PC with an RTX 3080.

- Windows only (cmd launchers). There are no prebuilt binaries: you build the engine fork yourself.
- Pinned to Stink-O/horizon `mod-api-input-ui-render-world` at the commit in `engine/BASE.txt`; newer Horizon needs
  the patches rebased.
- Skies is a client mod: in multiplayer, each player sees their own sky.
- Ranges applies to new worlds and the Overworld only (the Nether and End stay vanilla).
- Continents: each 256 km tile of the map takes about 9 seconds to make the first time it is needed, every start
  (it is not saved yet).
- Integrated GPUs get a shorter far-terrain cap, so less of the ranges shows.
- Vanilla rain sounds still play under Skies.
- Aurora is chosen in `settings.txt` only; the game's Options have no switch for it yet. Its shadows reach about 130
  blocks (medium) and its water reflects only what is on screen, falling back to the sky.
- Other shader packs (`HORIZON_SHADER_PACK`) still work; Aurora's sunrays and bloom step aside under them.
- The launcher's starter takes the Launch API's `--fullscreen` and `--player-dir` (used by other launchers) but
  can't pass them on: the fork's game is older than them.

## How the pieces fit

```
play.cmd ──► tools/setup_home.py        game home ready; Skies and Rivers copied in from skies/dist, rivers/dist;
        │                               aurora:<quality> in horizon-graphics.txt
        ├──► ranges/make_world.py       new world: writes its own worldgen into saves/<world>/horizon-worldgen
        └──► bin/horizon-ctl launch     starts bin/horizon-client.exe

Horizon launcher, instance Big Skies ──► bin/launcher/horizon-client.exe (launcher/, imported by add-to-launcher.cmd)
        the same steps in the instance's folder, then bin/horizon-client.exe

frame:  Aurora shadow map ──► world + far terrain (lit by Aurora; its water) ──► Skies post pass (sky, clouds, fog,
        rain) ──► Aurora sunrays, bloom ──► HUD
        Skies ──render.set-lighting──► Aurora (how much sun gets through, the sky's colours)
```

- **The game** (`bin/`, not in git) is the Horizon fork built with the patches in `engine/patches`, which add:
  - smooth far terrain (`farTerrain:smooth`, off by default in the engine; this package turns it on), and no pale
    water curtain where far terrain meets loaded chunks (0001, with seam and settings fixes in 0005 and 0006);
  - a world's `horizon-worldgen` folder adding or replacing worldgen data, for chunks and far terrain alike. Ranges
    depends on this (0002, with fixes in 0007, and the `height_map` tuning tool, fixed in 0008; its `--raw` grid
    and `--biomes` counts are 0011 and 0012);
  - a world folder's own saved seed beating `--seed`'s default of 0 (0003);
  - a shader pack reading the picture a mod's post pass drew. Without this, Aurora would hide the Skies sky (0004);
  - `world.read-climate` for mods: the world generator's biome, temperature and rainfall for any columns, which Skies'
    clouds and snow line follow (0009);
  - a mod pass's `frame.time.x` running in real time, as documented; it was always 0, freezing Skies' near rain (0010).
  - `world.push-player` pushing the boat a player rides, so a mod can make a river's current (0013);
  - the Continents map in the engine: the `horizon:continents` density function, which reads the map's height,
    climate and river channels, and the generator filling its rivers and lakes with water (0014);
  - each Continents river's current in the map, and `world.read-density` for mods: any of a world's own density
    functions at any positions, which Rivers reads the current through (0015);
  - Aurora, the game's own shader, off unless `horizon-graphics.txt` picks a quality (`aurora:low|medium|high`):
    sun and moon shadows (0016), per-pixel dynamic lights (0017), water (0018), sunrays (0019), bloom and a gentle
    grade (0020), and `render.set-lighting`, a sky mod's light for it (0021).
  - Aurora's distant water without rings or kelp flicker (0022), and `commands.usage`, so the chat suggests a mod's
    sub-commands (0023);
  - far terrain kept for a return: tiles the view leaves are kept 10 minutes (512 MB at most) and taken back on a
    teleport home instead of sampled again (0024), the edge with the near chunks sampled fresh (0025);
  - soft biome edges, off unless picked: grass, leaves and water changing colour over about 30 blocks
    (`softBiomes` in `horizon-graphics.txt`), and surface blocks meeting in interlocking tongues
    (`horizon:surface_edge_blend` in a world's noise settings, which new Ranges and Continents worlds set) (0026);
  - `render.set-water-flow`: a mod's map of which way the water runs, drawn as vanilla's flowing water heading
    downstream, Aurora's waves drifting with it; Rivers gives it (0027).
- **Skies** draws in a mod post pass and owns the weather, the sky and fog. Aurora lights the world before that pass,
  and its sunrays and bloom come after it, so Skies' clouds block the rays. Skies tells Aurora how much sun gets
  through its clouds and what its sky looks like (`render.set-lighting`); without Skies, Aurora goes by vanilla's rain
  and thunder.
- **Continents** is a map the engine makes (patch 0014), read by a preset `make_world.py --preset continents`
  writes. See `ranges/continents/README.md`.
- **Rivers** reads each river's current from the map where the player is (patch 0015) and pushes the player, or
  the boat they ride, downstream (patch 0013). Outside a Continents world it does nothing.
- **Ranges** is data, not code: the vanilla worldgen, rescaled, written into each new world. Nothing of Mojang's is
  in this repo; `make_world.py` builds it from the resources the Horizon launcher prepared from your own Minecraft.

## Where things live

- **Launcher instance:** `%APPDATA%\horizon\instances\big-skies`, its own worlds and settings, set up the same
  way the first time it starts (see [From the Horizon launcher](#from-the-horizon-launcher)).
- **Game home:** `%APPDATA%\horizon-skies` (worlds in `saves\`, settings, logs in `logs\`). `COLLECTION_HOME` points
  `play.cmd` at another one, for tests. If the home does not exist, the first start makes it: options, keys and name
  copied from `%APPDATA%\horizon`, vanilla clouds and the game's own fog and rain off (Skies draws its own), far
  terrain at 512 chunks (about 8 km) and smooth. After that your settings are left as you set them.
- **Engine source:** the fork checkout `%USERPROFILE%\horizon-orbital`, local branch `big-skies`, on top of
  `Stink-O/horizon` branch `mod-api-input-ui-render-world` at the commit in `engine/BASE.txt`. That GitHub repo is
  not ours to push to, so the changes are kept here as patches.
- **Aurora source:** in the engine fork (`gfx/aurora.rs`, `gfx/sunrays.rs`, `gfx/glow.rs` and their shaders,
  `aurora.wgsl` and `terrain.wgsl`), kept here as patches 0016 to 0021.

## First-time setup

1. **Minecraft and Horizon.** You need Minecraft: Java Edition. Install the Horizon launcher and open it once, so it
   prepares the 26.3 resources from your copy of the game. A GPU with Vulkan or DirectX 12 is needed.
2. **Tools.** Git; Rust from rustup (stable, 1.85 or newer, MSVC toolchain) plus
   `rustup target add wasm32-unknown-unknown`; Visual Studio Build Tools with "Desktop development with C++";
   Python 3 from python.org with "Add to PATH" ticked.
3. **The engine**, cloned next to this repo in your user folder:
   ```
   cd %USERPROFILE%
   git clone -b mod-api-input-ui-render-world https://github.com/Stink-O/horizon horizon-orbital
   cd horizon-orbital
   set /p BASE=<"<this repo>\engine\BASE.txt"
   git switch -c big-skies %BASE%
   for %f in ("<this repo>\engine\patches\*.patch") do git am "%f"
   ```
4. **Build:** `tools\build.cmd`. It finds the Visual Studio tools itself; the first build takes a while.
5. **Play:** double-click `play.cmd`, or run `add-to-launcher.cmd` once and play **Big Skies** from the Horizon
   launcher.

## Troubleshooting

- **"The game is not built yet"** or **"Horizon Skies is not built yet"**: run `tools\build.cmd` and read its first
  error. The usual causes are a missing `wasm32-unknown-unknown` target or missing C++ build tools.
- **"No prepared 26.3 resources found"**: open the Horizon launcher and let it finish preparing 26.3, or set
  `HORIZON_RESOURCES` to `%APPDATA%\horizon-launcher\versions\<version>\.local\horizon-client\26.3`.
- **"Python 3 is needed"**, or the Microsoft Store opens: install Python from python.org with "Add to PATH", or turn
  off the `python.exe` App execution alias in Windows settings.
- **"... is on X, not big-skies"**: `git -C %USERPROFILE%\horizon-orbital switch big-skies`.
- **The game will not start or closes**: see `%APPDATA%\horizon-skies\logs\latest.log`. Extra game arguments go in
  `HORIZON_EXTRA`, for example `set HORIZON_EXTRA=--render-distance 16`.
- **Starting over**: delete `saves\<world>` in the game home to make that world again, or rename the whole game home
  to get the first-run settings back. `python ranges\make_world.py --world NAME --refresh` re-applies Ranges to an
  existing world's new chunks only.
- **Rivers turned off** (`rivers=off`, or `/rivers off` until the next start) leaves the rivers still water.
- **Skies on or off:** `play.cmd` turns vanilla's clouds, fog and weather off or on to match whenever the `skies`
  setting changes; between changes your own choices in Options stand.

## Working on it

- **Engine changes:** commit them on `big-skies` in the fork, then run `engine\export.cmd` and commit here, so this
  repo's history shows every engine change. Rebuild with `tools\build.cmd`.
- **Skies:** edit `skies/mod`, then `tools\build.cmd` (or `python skies\tools\build.py` in a Visual Studio prompt).
  `tools\build.cmd` writes `skies/mod/.cargo/config.toml` so the mod builds against the local engine checkout.
- **Rivers:** edit `rivers/mod`, then `tools\build.cmd` (or `python rivers\tools\build.py`).
- **Ranges tuning:** see [the legacy Ranges preset](ranges/LEGACY.md). For Continents, see [the native Ranges mod](ranges/README.md).
- **Aurora:** an engine change like any other (see Engine changes). `horizon-ctl aurora off|low|medium|high`
  switches it in a running game, and `horizon-ctl aurora debug` shows the light alone on terrain.
- **Skies on upstream Horizon:** `python skies\tools\build_native.py` makes `skies\dist\skies.hnmod`, a native mod
  for the official launcher (weather only; see `skies/README.md`, "On native Horizon").
- `git status` here shows source changes only: `bin/`, `skies/dist/`, `rivers/dist/` and the generated cargo
  configs are ignored.

## Credits

See `NOTICES.md`.


---

## Old NOTICES.md

# Notices

- **Horizon** (`bin/`, built locally): Horizon by Ludovic, MIT License, built from Stink-O's mod-API fork
  (https://github.com/Stink-O/horizon, branch `mod-api-input-ui-render-world`). `tools/build.cmd` copies the
  fork's license and third-party notices into `bin/` (`LICENSE-horizon.txt`, `THIRD_PARTY_NOTICES-horizon.md`).
- **Engine patches** (`engine/patches`): changes to Horizon, under Horizon's MIT License.
- **Horizon Skies** (`skies/`): Copyright (c) 2026 James Vickers, MIT License. Original code; the published
  techniques it implements are credited in `skies/NOTICE`. Its native build (`skies/native/`) adapts Orbital
  Laser's native glue, SDK and post pass (https://github.com/Stink-O/orbital-laser, MIT License, Copyright (c)
  Stink-O); the license text is in `skies/NOTICE`.
- **Horizon Rivers** (`rivers/`): Copyright (c) 2026 James Vickers, MIT License. Original code.
- **Horizon Ranges** (`ranges/`): original, MIT License. It builds its preset from the vanilla worldgen the Horizon
  launcher prepared from your own copy of Minecraft, so no Mojang data is included here.
- **Aurora** (engine patches 0016 to 0021): the game's own shader, original code under Horizon's MIT License. No
  code from Complementary or other shader packs is used. It implements published techniques: cascaded shadow maps
  with Poisson-disc filtering, screen-space reflections, Schlick's Fresnel approximation, screen-space light shafts
  (Mitchell, GPU Gems 3), a dual-filter bloom with Karis's brightness-weighted average (Jimenez, "Next Generation
  Post Processing in Call of Duty: Advanced Warfare") and interleaved gradient noise (Jimenez). An earlier Aurora, a
  shader pack written with ChatGPT (Codex), was replaced by it.

Horizon Skies, Rivers, Ranges, Aurora, the engine patches and the tooling were written with Claude (Anthropic).

Horizon is unofficial and not affiliated with Mojang or Microsoft; playing needs your own copy of Minecraft: Java
Edition. Minecraft is a trademark of Mojang Synergies AB.
