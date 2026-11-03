# Horizons: Big Skies

Big weather over big terrain for Horizon (the Rust rewrite of Minecraft: Java Edition, mod-API fork). Four pieces,
started together from one launcher:

| Piece | Folder | What it does | Turn it off |
|---|---|---|---|
| **Horizon Skies** | `skies/` | Regional weather: a physical sky, volumetric clouds, storms you can watch arrive from kilometres away, fronts, showers, valley fog, distance-aware thunder | `mod.skies:false` in the game home's `horizon-mods.txt` |
| **Horizon Ranges** | `ranges/` | Big terrain for new worlds: landforms 4x wider, long mountain ranges, summits around y 300 | `terrain=vanilla` in `settings.txt` (new worlds only) |
| **Smooth far terrain** | `engine/` | The far view drawn as smooth, shaded slopes instead of block columns | `farTerrain:blocky` in the game home's `horizon-graphics.txt` |
| **Aurora** | `aurora/` | Bloom, a gentle colour grade and edge smoothing, drawn over the Skies picture | `aurora=off` in `settings.txt` |

![Ranges seen from y 320](ranges/preview.png)

## Play

Build once (see [Build](#build)), then double-click `play.cmd`. The first time it makes a world called **Ranges**
with a random seed; after that it opens the same world. Keep the game closed while a world is being made.

```
play.cmd                       the world in settings.txt (Ranges)
play.cmd Alps                  another world, made with Ranges terrain if it does not exist
play.cmd Plains vanilla        a new world with vanilla terrain
play.cmd Alps seed 12345       ...made with seed 12345
play.cmd noaurora              this start without Aurora (aurora turns it on)
```

Words can go in any order. `settings.txt` holds the defaults: the world, the terrain for new worlds, and Aurora on
or off. A world keeps the terrain it was made with.

In game: `/skies` shows the forecast (`/skies storm`, `/skies front`, `/skies dawn`, `/skies speed 10`). Find
mountains with `/locate biome minecraft:jagged_peaks` (or `stony_peaks`, `snowy_slopes`, `frozen_peaks`).

## How the pieces fit

```
play.cmd ──► tools/setup_home.py        game home ready; Skies mod copied in from skies/dist/skies
        ├──► ranges/make_world.py       new world: writes its own worldgen into saves/<world>/horizon-worldgen
        └──► bin/horizon-ctl launch     starts bin/horizon-client.exe
                 HORIZON_SHADER_PACK=aurora (when on)

frame:  world + far terrain ──► Skies post pass (sky, clouds, fog, rain) ──► Aurora (composite, final) ──► HUD
```

- **The game** (`bin/`, not in git) is the Horizon fork built with the four patches in `engine/patches`:
  1. smooth far terrain (`farTerrain:smooth`, off by default in the engine; this package turns it on), and no pale
     water curtain where far terrain meets loaded chunks;
  2. a world's `horizon-worldgen` folder adds or replaces worldgen data, for chunks and far terrain alike. Ranges
     depends on this;
  3. a world folder's own saved seed beats `--seed`'s default of 0;
  4. a shader pack reads the picture a mod's post pass drew. Without this, Aurora would hide the Skies sky.
- **Skies** draws in a mod post pass and owns the weather. Aurora only reads the finished colour picture: it never
  reads or writes Skies' weather, and uses no depth, so it works the same over smooth or blocky far terrain.
- **Ranges** is data, not code: the vanilla worldgen, rescaled, written into each new world. Nothing of Mojang's is
  in this repo; `make_world.py` builds it from the resources the Horizon launcher prepared from your own Minecraft.

## Where things live

- **Game home:** `%APPDATA%\horizon-skies` (worlds, options, logs). `COLLECTION_HOME` points `play.cmd` at another
  one, for tests. If the home does not exist, the first start makes it: options, keys and name copied from
  `%APPDATA%\horizon`, vanilla clouds and the game's own fog and rain off (Skies draws its own), far terrain 512 blocks
  and smooth. After that your settings are left as you set them.
- **Engine source:** the fork checkout `%USERPROFILE%\horizon-orbital`, local branch `big-skies`, on top of
  `Stink-O/horizon` branch `mod-api-input-ui-render-world` at the commit in `engine/BASE.txt`. The fork's GitHub
  repo is not yours to push to, so the changes are kept here as patches.
- **Aurora source:** made by ChatGPT (Codex) in `Documents\Codex\2026-11-03\id-like-you-to-build-a`, which also holds
  its fuller pack for newer Horizon builds. `aurora/` is a copy of its Skies edition.

## Build

Needs Rust, the Visual Studio build tools and Python 3, and the Horizon launcher run once (so the 26.3 resources
are prepared).

```
tools\build.cmd
```

It builds the fork checkout (default `%USERPROFILE%\horizon-orbital`, which should be on `big-skies`) and copies
the game into `bin/`, then builds the Skies mod into `skies/dist/skies`. To set the engine up somewhere new:

```
git clone -b mod-api-input-ui-render-world https://github.com/Stink-O/horizon horizon-orbital
cd horizon-orbital
git switch -c big-skies <commit in engine/BASE.txt>
git am <this repo>\engine\patches\*.patch
```

## Working on it

- **Engine changes:** commit them on `big-skies` in the fork, then run `engine\export.cmd` and commit here, so this
  repo's history shows every engine change. Rebuild with `tools\build.cmd`.
- **Skies:** edit `skies/mod`, then `tools\build.cmd` (or `python skies\tools\build.py`).
  `skies/mod/.cargo/config.toml` builds against the local fork checkout.
- **Ranges tuning:** see `ranges/README.md` (relief maps without starting the game).
- **Aurora:** changes belong in its own project first; copy its Skies edition into `aurora/` after.
- `git status` here shows source changes only: `bin/` and `skies/dist/` are build output and ignored.

## Notes

- Aurora is a light finishing pass. Its edge smoothing also softens fine texture detail a little.
- The older launchers (`%USERPROFILE%\horizon-skies\play-skies.cmd`, `%USERPROFILE%\horizon-terrain\play-ranges.cmd`)
  still run the fork's own build folder. This repo now holds the source of Skies and Ranges.

## Credits

See `NOTICES.md`.
