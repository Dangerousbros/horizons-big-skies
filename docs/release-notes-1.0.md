# Hydrology 1.0

*Paste this as the GitHub release's notes. The registry reads the release notes as the changelog.*

Hydrology is three native mods for [Horizon](https://github.com/horizon-rust/horizon) (Minecraft: Java Edition 26.3),
made to be played together. Each also works alone. Everything is built from vanilla blocks, or drawn and played on your
client: no new blocks, items or mobs, and vanilla worlds are unchanged. One small, deliberate gameplay addition: in
Ranges worlds a vanilla sniffer now and then spawns on the deep lush caves' mossy floors (vanilla sniffers never spawn
on their own).

**Needs Horizon Nightly 2026-11-08, commit `fdc87ae`.** Windows. Install from the launcher's Mods page, or drop the
three files below in an instance's `horizon-native-mods/` folder and build. Steps and settings are in the
[README](https://github.com/Dangerousbros/horizons-big-skies#readme).

| File | Mod | Version |
|---|---|---|
| `ranges.hnmod` | Ranges | 1.0.0 |
| `big_skies.hnmod` | Big Skies | 1.0.0 |
| `wilds.hnmod` | Horizon Wilds | 1.0.0 |

SHA-256 of each file:

| File | SHA-256 |
|---|---|
| `ranges.hnmod` | `f24e71eaa003d9a0bb60d03636237212030254340e0cea0d0b32dbf386290ec8` |
| `big_skies.hnmod` | `dfdfab8149f1be443741e106476037f898702a8844ea8cf10f24560d34894d79` |
| `wilds.hnmod` | `a666ee8441f1caa6039f58318004153857bbf0d6735f9d0f7bb3698dfe16c7c5` |

## Ranges: terrain

New worlds of the Default type become Ranges worlds while the mod is on.

- Continents in open sea, with long mountain ranges, plateaus, cliffed and sandy coasts, islands, fjords and deltas.
- Rivers that run from their mountain source to the sea in valleys they cut, with lakes, alpine tarns and waterfalls
  (fewer and better placed than vanilla's, and no lava falls).
- Small-scale ground: boulders and erratics, glaciers with moraines and meltwater lakes, shattered summits, scree
  cones, forest floors, river bars, and plants chosen by the land they grow on.
- Geothermal country: geysers and hot springs, with surface lava only in small volcanic areas.
- Features near water (springs, village streets and the like) sit at the right height in Continents worlds: a fix in this release, checked by a 96-chunk test with no mismatches.
- Caves with a character: lush and dripstone caves widened, and copper, crystal, mushroom, ice, desert and oasis
  caves, in regions you can find.
- Deep lush caves with life in them: deep clay-bedded pools where axolotls spawn, dark water deep down for glow squid,
  torchflowers and pitcher plants on the moss, and now and then a sniffer on the mossy floors (a deliberate small
  addition: vanilla sniffers never spawn on their own; at most two within 96 blocks).
- Copper caves with slag streams: lava channels banked with basalt and blackstone, welling up at a magma fissure and
  ending in a small pool, now and then with a block of raw copper or raw iron at the end. Their steam vents stand
  taller, on chimneys of grates over beds of magma.

## Big Skies: weather and sky

- Weather as a place: storms, showers, fronts and overcast decks are born, drift with the wind and die. You can watch a
  thunderstorm on the horizon while the sun shines where you are.
- A physical sky (blue noon, gold sunsets, violet twilight), real-scale volumetric clouds, distant rain shafts, anvils
  and lightning, and thunder that grows from a far rumble to a crack by distance.
- Valley fog on calm mornings, rainbows after rain, mist and spray rainbows at waterfalls, the northern lights on clear
  cold nights, snow on the peaks while it rains in the valleys.
- Weather in view most of the time: a few cumulus on the horizon even on a clear day, cloud that thins at night rather
  than vanishing, more showers and rainy days, and a showery first day in a new world. Deserts and badlands keep their
  high, fair skies.
- Each world keeps its own weather. A singleplayer or LAN-hosted world keeps its sky in its own save folder
  (`<world>/big_skies/sky.dat`), so it goes with the world's backups; a server elsewhere is kept in the mod's own data
  folder (`worlds/<key>/`). A new world starts with a fresh sky, and `/skies` changes stay in the world they were made
  in. Sky quality and vanilla weather sync are yours and follow you everywhere.
- It turns the game's own clouds, fog and rain off itself while the sky draws, and back on when it stops. Weather-changing commands need operator level 2.
- With Ranges, clouds follow the climate under them; on its own it works over any terrain.

## Horizon Wilds: ambience

- A soundscape of 138 CC0 field recordings that follows you from meadow to forest to cave: wind, water by the width of
  the river, waterfalls, shore, birds, insects, frogs, owls, deserts and savannas, and caves with their own air, drips,
  creaks and underground rivers.
- Undergrowth (grass, ferns, bushes, flowers) drawn on bare ground that bends with the wind and parts for your feet,
  and drifting life: pollen, fireflies, butterflies, leaves, dust.
- Caves sound like caves only under the land's own rock: standing under trees, or in a house built into a hillside,
  keeps the surface sounds. A cave echo that follows the room's size without bending pitch, and copper caves a little
  quieter (−4.4 dB).
- Waves and surf on shores, a water look that works without shaders, and shells, starfish and driftwood on beaches.
  The copper caves' slag streams are drawn as molten metal (a dark crust drifting in plates over glowing seams, the
  air shimmering over it) and glop and hiss; their steam vents burst every 9 to 16 seconds in a roaring jet of steam
  that catches the bulbs' light. Like the water look, it needs no shader pack.
  The water look stays out of the Nether and the End, so the lava sea's edges are the game's own, and the overworld's
  map of rivers and sea is no longer heard there.
- With Big Skies the wind that bends the grass is the sky's wind; with Ranges the sounds follow the real map.

## Known issues

- No shared sky in multiplayer: each player runs their own weather and hears their own birds. Servers without Big
  Skies all share one sky on your side.
- A house dug more than about 20 blocks into a mountain still sounds like a cave.
- New terrain only in new worlds; saved chunks never change.
- Ranges tiles take a few seconds to generate the first time; the far terrain shows rivers dry and none of the small
  plants.
- Wilds' waves, plant wind and the newest cave sounds were tuned mostly on test scenes, not much in the real game.
- Wilds keeps about 200 MB of sound in memory; no echo yet on the game's own sounds in caves.
- Gravel can hang at cave roofs, as in vanilla.
- Nether and End have had little testing with the mods on.
- A one-sided rock wall can stand beside small streams in layered dry country (candidate at 5332 4936 on seed 20261112, unconfirmed).
- Not yet seen in game: the sky on then off then the Nether and back; birds going quiet when walking into a cave from a pit; village streets and springs by streams after the water-height fix.
- If you keep vanilla clouds off on purpose, you get them back when Big Skies stops.

## Credits

By James Vickers, MIT licence. Sounds: 138 CC0 recordings from Freesound and OpenGameArt, credited file by file in
`horizon-wilds/mod/api/data/sounds/NOTICE.md`. Libraries (cpal, symphonia, bytemuck, glam, log, pollster), the sky's
published techniques and Orbital Laser's native glue (Stink-O, MIT) are in `NOTICES.md`. Built on Horizon by Ludovic
Marie and the Horizon contributors (MIT), and on horizon-mixins (levzzz, MIT).

**AI disclosure.** The code, tools and documentation in Hydrology were written with Claude (Anthropic), directed, tested and played by James Vickers. The project welcomes AI-assisted contributions.
