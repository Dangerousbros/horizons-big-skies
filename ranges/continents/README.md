# Ranges Continents (prototype)

An offline prototype, not yet in the game: a world of large continents in an ocean, each with every major
climate and true river networks. It answers whether the next Ranges can be built "rivers first", so rivers
always run downhill to the sea or a lake, which noise terrain alone cannot do (Ranges' own terrain gives
catchments of at most about 20 km²).

```
python ranges/continents/continents.py OUT_DIR [--seed 1] [--size 1024] [--cell 250] [--steps 60] [--continents 6]
```

About two minutes for the 256 km world below. It needs Python with numpy, scipy and Pillow.

![The world, seed 1](map.png)

How it is made:

- **Continents.** Large ellipses stretched roughly north-south, each with two to four lobes (peninsulas
  and bulges), their coasts warped and roughened by noise, an ocean between each. About 29% land.
- **Mountains.** Each continent has a main spine near its windward (west) coast and a lesser range inland
  at an angle, with hill country between and broad lowlands at the coasts.
- **Terrain from uplift and erosion.** The land rises with that pattern while rivers cut it down by the
  stream-power law (erosion grows with a river's water and its slope), solved implicitly as Braun &
  Willett (2013) do, with hollows filled by priority flood (Barnes et al. 2014). So valleys are where
  the rivers are, and the rivers join into networks. A few basins sink as the land rises round them:
  lakes, most in the mountains' foothills.
- **Rain.** A westerly wind takes up moisture over the sea and drops it where the ground rises under it.
  The windward slopes are soaked and the land in their lee lies in a rain shadow. Warm air carries more.
- **Temperature.** Each continent runs cold in its north to hot in its south, milder by the sea and
  colder with height, so every continent has hot-wet, hot-dry, cold-wet and cold-dry country.
- **Rivers.** The water each place gathers from the rain above it. A stream from about 4 km² of rain, a
  river from 25.

![The largest continent, close up](closeup.png)

`summary.json` gives each continent's area, its climates' shares, its river mouths and biggest basins,
its longest river and its lakes. `climate.png` shows the four climates (green hot-wet, sand hot-dry, blue
cold-wet, grey cold-dry; white alpine; rivers blue).

Not done yet: putting it in the game. Minecraft worlds go on forever, so the continents must be laid
out tile by tile, each tile the same wherever generation starts. The generator has to read the map: the
height, and the climate for vanilla's biome choice. A data pack can't do that, so it would be a native
mod. The rivers then need their channels cut, stepping down in pools and rapids, with a current.
