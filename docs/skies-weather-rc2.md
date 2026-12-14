# Big Skies RC2: each world its own weather, and weather in view more often

James played RC1 (67180ee) and said he didn't think he saw any natural weather. He asked for rain and cloud to be a
bit more common, and for some clouds in the distance at any given time, except in the desert. This branch
(`claude/skies-weather-rc2`, from `claude/modpack-synergy` **67180ee**) tunes how often Big Skies' weather comes. It
does not change how the weather looks. It also fixes a bigger fault James found next: the weather carried over between worlds.

## 1. Each world keeps its own weather (the bigger fault)

James found that a new world, or another save, kept the old world's weather, and that a `/skies` change in one
world reached the next one he joined.

- **Cause:** Big Skies kept one sky per install. The weather lived in the mod's in-memory state on the window's
  thread and was saved to one file, `<mod data>/big_skies/state`. Nothing reset it when the player joined or left a
  world.
  - A new world went on with the systems in memory.
  - Because the day count comes from the world's clock, every new world also replayed the same sequence of days.
  - The holds (`/skies weather`, `wind`, `speed`, `clear`) were saved in that same file, so they followed the player
    everywhere.
- **Fix:**
  - **Glue (`skies/native/glue.rs`).** On joining, the window asks the server half which world it is in (request 7,
    answer 13). The server answers with a key, an FNV-1a hash of the world's seed and its folder, so a new world made
    in an old one's folder counts as another world. It also records that world's folder in a process-wide map
    (`WORLDS`).
    - The window keeps the sky in `<world>/big_skies/` when its server runs in this game (singleplayer, a LAN host),
      so the sky goes with the world's backups.
    - For a server elsewhere it uses the mod's own `worlds/<key>/`.
    - A server without Big Skies never answers. After 10 s the window uses a single shared key
      (`server-without-big-skies`).
    - On level unload the world is cleared.
  - **Mod (`skies/mod/src/lib.rs`).** `follow_world` runs first in each tick.
    - On leaving a world, it saves the weather to that world's `sky.dat` and stops the sky.
    - On joining another world, it drops everything of the last one (systems, holds, grid, land, forced fog and
      aurora). It then loads that world's `sky.dat`, or begins a fresh sky as on a first run.
    - Commands that change the weather are refused out of a world.
    - Quality and sync are the player's own: they move to a `settings` file in the mod's folder, read once from the
      old `state` file to carry them over.
  - **SDK (`skies/native/engine/horizon_sdk.rs`):** `game::get_world()`.
- **Test:** `tools/commands/engine_settings.rs` adds `each_world_keeps_its_own_weather`. It runs the real engine
  crate through its exports:
  1. In world A, set rainy weather, a held south wind, speed 2, quality high and sync off.
  2. Leave A. Weather commands are refused.
  3. Join B. Its sky is fresh, with A's quality and sync.
  4. Set clear weather and a north wind in B.
  5. Back in A, A's weather is unchanged.
  6. Go straight from A to a new world C. C is fresh.
  7. Restart. B and A each have their own weather again.

  The old code fails this test at step 3.
- The frames example (`tools/modpack/examples/skies_frames.rs`) has no server half, so it sets its world itself.

## 2. Weather in view more often

## How Skies picks the weather (as found)

- **The days:** each in-game day has a character (clear, fair, showery, thundery, overcast or rainy). It is drawn
  from the day before (`Regime::next`), and **day 0 was always fair**. The day count comes from the world's own
  clock, so every new world started on a fair day at 6:00, even on an install whose sky state was saved.
- **The systems:** each kind of day wants a number of each system round the player: cumulus fields, showers, storms,
  fronts and decks (`Regime::targets`). Heaped cloud is scaled by the hour's heating (`target`). At night and at
  dawn the cumulus fell to a quarter, and a clear day had 3 fields (1 at night) and almost no background cloud
  (0.02).
- **Where they form:** systems are born 9 to 34 km from the player (cumulus from 3 km), weighted by the air's
  humidity and warmth (`step`). When a new world starts, or the player reaches an empty sky, `populate` scatters
  systems through their lives.
- **The background:** `raster_rows` adds a thin scattered cumulus everywhere, by humidity and the hour. It is cut
  over arid land.

## What changed for frequency (`skies/mod/src/sim.rs` only)

| Change | Why |
|---|---|
| **Day-to-day weights** (`Regime::next`): clear spells are shorter, showery and rainy days commoner, thundery about the same. Long-run share of days: clear 18→9%, fair 28→24%, showery 18→28%, thundery 10→9%, overcast 13→12%, rainy 12→18%. | More rain; storms stay special. |
| **A clear day** keeps 6 cumulus fields (was 3) and background cover 0.05 (was 0.02). | A few cumulus on a clear day's horizon. |
| **A fair day** has 3 showers (was 1); **a showery day** 11 (was 9); **a rainy day** 3 fronts (was 2). | More rain, and showers to be seen. |
| **At night**, cumulus fall to 45% of the day's number (was 25%), and the background cover to 45% (was 30%). | Cloud thins at night rather than vanishing; nights were most of the empty skies. |
| **A new world's first day is showery** (was fair), **with no thunderstorm on day 0**. | Weather in view from the first minutes, without a storm on every arrival. |
| **Showers can be born from 2.5 km** (was 9 km). | Showers sometimes grow over the player rather than dying on the horizon. |
| **Over arid land** (Ranges' `arid`), showers and storms are born 70% less often, both when they spawn and when `populate` fills the sky. | Deserts and badlands keep their high, fair skies. |

The look is unchanged: each system's shape, size, height, rain and the shader are as before. The sky is a little
cloudier on average: near the player by day it is 33–37% cloud, against 27–32% before.

Vanilla's own weather is untouched beyond what Skies already drove: rain overhead still switches vanilla's rain on
through the same `sync` (precip > 0.26).

## Proof

### Off-game weather statistics

`skies/tools/weather_stats` compiles Skies' own `sim.rs` and `noise.rs` unchanged and runs new worlds over many seeds,
one biome all round at a time. It uses Ranges' land, with `arid` 1 for desert and badlands and 0.5 for savanna. It
steps the sim as the game does, from 6:00 on day 0, and looks every 10 s in the first hour, then every minute.

- **Cloud in view:** the grid the mod hands the shader is read with the shader's own cloud threshold, applied to its
  own noise volume. Rays all round, 2–30° up, meet the cloud layer over the cells they reach. Clouds are "in view"
  when ≥ 2% of that band is cloud: a handful of distant cumulus.
- **Rain in view:** a cell within 25 km rains past vanilla's threshold (0.26).
- **Rain here:** vanilla's rain is on overhead.
- **Storm seen:** a storm core lies within 25 km.

```
cargo run --offline --release --manifest-path skies/tools/weather_stats/Cargo.toml -- 32 6
```

Each run covers 32 new worlds per biome, 6 in-game days each (2 real hours). Full tables are in
`docs/skies-weather-rc2/stats-before.txt` and `stats-after.txt`.

| biome | no cloud in view | rain in view | rain overhead | storm seen | 1st rain in view (median / p90 min) | 1st storm (median min) |
|---|---|---|---|---|---|---|
| plains | 18% → **3%** | 45% → **72%** | 6% → **9%** | 21% → 19% | 7.5 / 26 → **0 / 0** | 78 → 66 |
| forest | 16% → **2%** | 46% → **75%** | 5% → **9%** | 22% → 19% | 7.5 / 26 → **0 / 0** | 77 → 65 |
| taiga | 18% → **2%** | 45% → **74%** | 4% → **9%** | 20% → 19% | 6.3 / 43 → **0 / 0** | 81 → 66 |
| snowy plains | 23% → **3%** | 40% → **72%** | 5% → **9%** | 0% → 0% | 7.3 / 44 → **0 / 0** | none → none |
| jungle / swamp | 16% → **2%** | 45% → **76%** | 6% → **9%** | 22% → 19% | 7.5 / 56 → **0 / 0** | 77 → 65 |
| ocean | 16% → **3%** | 47% → **75%** | 6% → **9%** | 21% → 20% | 7.5 / 26 → **0 / 0** | 77 → 65 |
| savanna (dry) | 29% → 15% | 37% → 59% | 5% → 9% | 15% → 13% | 22 / 80 → 0 / 0 | 92 → 101 |
| desert, badlands (dry) | 35% → 28% | 37% → 48% | 5% → 10% | 15% → 8% | 22 / 80 → 0 / 26 | 92 → none in 2 h |

In a new world's first hour, the sky in a green biome held no cloud 16–22% of the time; it now does 2–4% of the
time. Rain was in view 29–35% of that hour; it now is 72–76%.

By kind of day (green biomes, after): a clear day still has an empty sky 30% of the time (most of it at night), but
clear days are now 7% of the time. Every other kind of day is empty ≤ 2% of the time.

### Tests

- `python tools/commands/run_tests.py`: 9 + 8 passed, the new `each_world_keeps_its_own_weather` among them. It
  compiles Skies' own `lib.rs` natively.

### Worlds Big Skies has never seen

These are worlds joined at a random day and hour (the harness's `any` mode, 32 worlds per biome, 2 days each;
`stats-any-before.txt` and `stats-any-after.txt`). The figures are for green biomes.

- **First cloud in view:** at once. The 90th percentile is 0 min, against 2–8 min before.
- **First rain in view:** the median is at once, and the 90th percentile is 13–14 min, against 16–30 min before.
- **Time with no cloud in view:** 1–5%, against 16–24% before.

### Joining another server, a read-only world, an unreadable sky file

These are tested off-game in `tools/commands/engine_settings.rs`.

- `a_server_elsewhere_keeps_its_sky_in_the_mods_folder`: the server half's key picks the folder (`world_folder` in
  `skies/native/commands.rs`, which the glue uses). The world's own folder is used only when its server runs in this
  game. Otherwise the mod's own `worlds/<key>` is used, so nothing is written to the player's saves. A key that isn't
  1–32 hex digits (`../../saves/World`, `..`, a drive path) is refused.
- `a_world_that_cant_be_written_or_read_still_has_a_sky`: a world whose sky file can't be written keeps its weather
  in memory, warns once and does not fail. A sky file that is broken, from another version or empty gives a fresh sky.

### Build (`--probe --server-tick --frames --wait 60`, no install)

| Check | Result |
|---|---|
| `features_probe` | 24/24 vanilla chunks the same in two generators |
| Server tick, `new` (as shipped) | 1165 ticks in 60 s, 0 over 50 ms; Skies' work peaks at 3.7 ms in one tick (p99 0.83 ms) |
| Server tick, `off` | 0 over 50 ms |
| Server tick, `old` | stalls, as it always has: the probe's reference for the climate read Skies replaced |
| `stage.lock` held | 972 s for build 1 (frames only, the old weather code, a full game recompile); 422 s for build 2 |

**Renders.** The frames example's new scenes show a new world at 1, 4, 8 and 12 minutes, from the same place, with
the same seed and Ranges' land. They are in `docs/skies-weather-rc2/frames-before` and `frames-after`, and side by
side in `new-world-before-after.png` (left before, right after). After the change there are more cumulus at every
time, of the same look, and cloud is still on the horizon at dusk. In the after frames `/skies status` lists 3–5
showers 8–29 km away, but none lies in the frames' view, so no rain shaft shows.

## Gaps

- **World switching is unverified in game.** Joining, leaving, switching saves and changing dimension (which unloads
  and reloads a level: the weather is saved, then resumed from memory under the same key) are checked only
  off-game, through the mod's exports, and by the build.
- **On a server without Big Skies,** every such server shares one sky (`server-without-big-skies`), as every world
  did before.
- **Old installs:** the old install-wide `state` file is left in place, unused except to carry over quality and sync
  once.

- **Not seen in game.** James should check that clouds and showers read as often as the numbers say, and that the
  sky isn't too busy.
- **The view measure is a model.** "In view" uses the shader's threshold on its noise, viewed from below, with no
  haze or lighting. It compares before with after fairly, but its percentages are not what the eye counts.
- **The biomes are uniform.** Each biome fills the whole 98 km climate grid. A real map mixes biomes, so a desert
  beside a forest will see the forest's showers.
- **Ranges' `arid` values for savanna** (0.5) are assumed, not read from Ranges.
- **Rain overhead is still uncommon.** The median first rain on the player is 69–86 minutes on a new world (was 86–116), about
  4 in-game days. Rain now passes in view constantly, but showers are small, so rain on the player still comes mostly
  from rainy days (35% of a rainy day). Making shafts wider would change the look, so it was left alone.
- The 7 `land.rs` unit tests in `skies/mod` were not run, for the same reason as in RC1: the WebAssembly SDK's host
  crate does not link outside the build. `land.rs` is unchanged; the new `arid` use reads `Climate::land_at`, which
  the harness exercises.
