# Horizon Ranges

Big terrain for Horizon's far view: continents, mountain ranges and valleys
scaled up so the distance shows mountain ranges instead of a patchwork of
small hills.

| | Vanilla | Horizon Ranges |
|---|---|---|
| Landform size | 1x | 4x (Large Biomes climate), peaks-and-valleys pattern 2x |
| Land above y 150 | ~0.3% | ~10% (varies by seed: 10-20%) |
| Highest summits | ~200-230 | ~300-315 |
| Rivers | narrow, in lowland valleys | every valley's river wider and deeper, and great rivers about 100 blocks wide that run for tens of kilometres and cut canyons through the ranges |
| Biomes, caves, ores, structures | vanilla | vanilla, placed by the stretched climate |

## Play

`play.cmd` at the top of Horizons: Big Skies makes new worlds with Ranges
terrain (see the main README). `make_world.py` can also make one by hand:

```
python ranges/make_world.py --world Alps [--seed 12345] [--home %APPDATA%\horizon-skies]
```

The game must be closed when a world is made. Find mountains with the vanilla
command `/locate biome minecraft:jagged_peaks` (or `stony_peaks`,
`snowy_slopes`, `frozen_peaks`).

**Smooth far terrain** is what makes the ranges read well from far away. It is
the `farTerrain:smooth` line in `%APPDATA%\horizon-skies\horizon-graphics.txt`,
which `play.cmd` sets when it first makes the game home. `farTerrain:blocky`
(the engine's default) keeps the far view in block columns.

### As a data pack, on upstream Horizon

Upstream Horizon (the official launcher's game) reads a world's data packs into
its world generator, far terrain included, so Ranges needs no engine changes
there:

```
python ranges/make_world.py --pack ranges.zip
```

On Create World, choose More > Data Packs, drop `ranges.zip` in and move it to
the selected side: the new world's overworld is Ranges (the pack replaces
`dimension/overworld.json`). Seed 1 gives the same land as `play.cmd`'s Ranges.
The pack is made from your own Minecraft's worldgen, like the worlds above, so
keep it for yourself rather than sharing it. Upstream has no smooth far terrain.

## How it works

`make_world.py` builds the preset from the vanilla worldgen that the
Horizon launcher prepared from your own Minecraft, so nothing of Mojang's is
copied here. It writes:

- `saves/<world>/horizon-worldgen/*.json`: noises, density functions, noise
  settings and the world preset (`horizon:ranges`), in Horizon's bundle form;
- `saves/<world>/data/minecraft/world_gen_settings.dat`: the seed, and an
  overworld generator naming `horizon:ranges` (Nether and End stay vanilla).

The Horizon fork reads a world's `horizon-worldgen` folder over its bundled
data (`WorldgenOverlay`, `VanillaTerrain::for_level`). Real chunks and the far
terrain both come from the same generator, so they always agree.

The changes from the vanilla overworld:

- climate from vanilla's Large Biomes noises; ridge noise one octave wider;
- `erosion` lowered by 0.2 and `continents` raised by 0.1, so more land is
  inland and mountainous (biomes follow, as they read the same values). Each
  shift fades out towards one end of its range. Erosion of 0.45 and over (the
  flattest land, where swamps, mangroves and the windswept biomes live) isn't
  lowered, and continentalness of -1.05 and under (the remotest ocean, where
  mushroom fields are) isn't raised. Without that fade, those biomes were a
  quarter to a fifth as common as in Large Biomes, too rare for `/locate` to
  reach. With it they are as common as in Large Biomes, and the mountain
  biomes keep their gains (about 2.7 times as much);
- `offset` = offset + 1.4 x max(offset + 0.35, 0): everything above about
  y 83 is raised, lowlands and coasts are left alone;
- `jaggedness` x 1.6, jagged noise at half frequency (broader, taller peaks);
- the terrain's top slide moved from 240-256 to 264-316, so the highest
  summits round off under the build limit (y 320) instead of being cut flat;
- rivers. Great rivers follow the zero line of their own broad noise
  (`great_river`, the ridge noise's octaves four times as broad), so each runs
  on for tens of kilometres. Near the line, `ridges` is squeezed towards zero,
  so the peaks-and-valleys pattern becomes the river's valley: vanilla places
  river biomes there and no jagged peaks. `offset` is then cut right down to a
  bed at about y 54, with banks sloping up for a few hundred blocks either side,
  so a great river runs broad through the lowlands and carves a canyon where it
  meets a range. Every other valley is cut up to 26 blocks deeper towards the
  same bed, so the ordinary rivers run wider and deeper too.

New worlds get the rivers. A world made before keeps its own saved worldgen
(see `--refresh` below).

## Tuning

Try values without the game, on a relief map:

```
python ranges/make_world.py --overlay-only %TEMP%\ov --stretch 1.4 --jagged 1.6 --erosion-shift 0.2 --inland 0.1
cargo run --profile fast -p horizon-world --example height_map -- <resources> --overlay %TEMP%\ov --preset horizon:ranges --seed 1 --size 256 --step 64 --out map.ppm
```

(`<resources>` is `%APPDATA%\horizon-launcher\versions\<version>\.local\horizon-client\26.3`.
Run the second command in the `horizon-orbital` checkout.) It prints the land
share and height percentiles and writes a shaded relief map: 256 x 256
samples 64 blocks apart cover about 16,000 blocks square. More
`--erosion-shift` gives more mountains, more `--stretch` makes them taller.
Past about 0.35 / 1.6 most of the land turns to highland. Rivers show best at
`--step 32`. `--great-depth 0` turns the great rivers off, and
`--river-depth 0` leaves the other valleys as vanilla cuts them.

Add `--biomes counts.tsv` to count each sample's surface biome (in samples
and km²). Comparing with `--preset minecraft:large_biomes` and no overlay
shows which biomes a change makes rarer. At `--size 512 --step 512` it covers
262 km square in about 20 seconds.

`make_world.py --world NAME --refresh` rewrites an existing world's worldgen.
Only chunks generated afterwards change, so expect seams at the old edge.

## Needs

- The Horizon engine with the worldgen and saved-seed patches
  (`engine/patches/0002` and `0003`), which the game in `bin/` has.
- Python 3 (standard library only).
