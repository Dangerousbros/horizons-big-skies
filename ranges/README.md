# Horizon Ranges

Ranges adds the Continents world generator to Horizon. It makes large continents with mountain ranges, plateau
benches, cliffed coasts, lakes and rivers that run downstream to the sea. Continents is a native mod for new
worlds.

At walking scale it adds boulders and erratics, valley and cirque glaciers with moraines and meltwater lakes,
shattered summits, scree cones, forest floors and river bars, all from vanilla blocks ([docs/small-scale.md](docs/small-scale.md)).

![Hillshade preview of mountains and plateaus on seed 20261112](continents/native-preview.png)

## Install and play

Install **Ranges** from Horizon's mod registry when it is published. The native package currently targets
Horizon Nightly `fdc87ae` (Minecraft 26.3).

1. Start Horizon with Ranges enabled. Open a world where you can run commands.
2. Run `/ranges new continents`, then return to the title screen.
3. Create a new world with the **Default** world type.

Run `/ranges` or `/ranges status` to see the current world's generator and the setting for new
Default worlds. `/ranges new vanilla` switches future Default worlds back to vanilla. `/ranges river X Z` (or `/ranges river ~ ~ ~`, which
completes like `/setblock`) tells you the river basin a block drains to and the nearest stream, river, wash or oxbow lake.
Every command completes in the chat box (docs/commands-and-settings.md).

## Configuration

The command writes `new_worlds=continents` or `new_worlds=vanilla` to `ranges.txt` in the game home. A non-empty
`RANGES_NEW_WORLDS` environment variable takes precedence when a new world is created. Set it to `continents`
or `vanilla`.

## Current limits

- Far terrain shows river channels dry.
- Near the player, river channels and banks are still blocky.
- Ranges surface strata and feature placement are still in development.

## Preview and older presets

Build and run [the preview tool](tools/preview) to inspect the map without the game:

```powershell
cargo run --release --manifest-path ranges/tools/preview/Cargo.toml -- view 20261112 -15504 -1296 4000 16 terrain.png
cargo run --release --manifest-path ranges/tools/preview/Cargo.toml -- tour 20261112 24000 tour.json
```

The same [three-stop tour](tools/continents-smoke-tour.json) can be run after changes to surfaces or features.
From a Windows desktop session, close Horizon and run the check with a Ranges-enabled game executable and
the release preview binary:

```powershell
python ranges/tools/ingame_check.py ranges/tools/continents-smoke-tour.json ranges/dist/smoke-check --game "<Horizon client path>" --preview "<ranges-preview path>"
```

The check uses a temporary game home and writes screenshots and a height report to the output folder. Use a
fresh output folder for each run. The expected height includes the map's river cuts and banks.

The [legacy Ranges preset](LEGACY.md) documents `play.cmd`, `make_world.py` and the data-pack setup.
