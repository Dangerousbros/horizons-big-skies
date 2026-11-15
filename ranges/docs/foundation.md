# The Continents foundation: Eulyxian's scale, real drainage, layered rock

Branch `claude/ranges-foundation-11512f`. This rebuilds the terrain under `ranges/native/continents/` so the land is at
the scale of Eulyxian (McMeddon's map). The changes:

- 16 km tiles of islands 3–9 km long, with sounds, fjords and islets;
- summits near y 300;
- every point within about a kilometre of the sea;
- a stream every 100–200 blocks, with the ground built outward from the streams;
- layered rock that wears into benches and walls.

The earlier valley, lake, tarn, cirque, delta and landform layers are gone (`valley.rs`, `cirque.rs`, `delta.rs`,
`landform.rs`, and the preview's `rivers`, `lakes`, `valleys` and `tour`). The new terrain does their work directly,
or leaves it to later work (see *Unmet targets*).

Renders (seed 20261112), to set beside `eulyxian-analysis/eulyxian-*.png`:

- [overview, 16 km](foundation/overview-16km.png)
- [massif, 3 km](foundation/massif-3km.png)
- [streams, 1 km](foundation/streams-1km.png)

## Design

### The tile (`tile.rs`)

Each tile is 16,384 blocks across, generated on a 512² grid of 32-block cells plus a 900-block margin, so neighbouring
tiles agree. Tiles are built in this order:

1. **Land and sea.** Noise gives about 70% land. Then up to 24 *sounds* are cut: each time, the point farthest from the
   sea is found, and if it lies more than 1250 blocks inland, a channel about 100–170 blocks wide is walked from it down to the
   sea. This keeps all land within about a kilometre of the sea without the lace water that noise isolines produce.
   `ops::distance(mask)` is the distance from each TRUE cell to the nearest FALSE one, so the inland distance is
   `distance(&land)`.
2. **Uplift and hardness, before erosion.** Uplift rises over the first 380 blocks inland. It is weighted by a
   mass-scale noise, by ridges along a random strike (fbm stretched 2.6× across it), and by troughs. The starting
   height has ±6 per cell of jitter, so streams don't comb into parallel gullies.
3. **Erosion.** 80 steps of implicit stream power (Braun–Willett, K = 0.115, m = 0.5) plus hillslope diffusion
   (0.12), on 32-block cells, with a priority flood and D8 receivers. Peaks are scaled to about 205 above sea.
4. **Streams.** A channel starts wherever 9 cells (about 9,000 m²) drain together. Each channel is a chain of
   *pieces* resampled every 4 blocks. Its level is the running minimum downstream of three things: the lowest ground
   along and beside the line, that ground less its *incision* (2 + 2.5·ln(1 + area) + 0.16·height, up to 34 blocks),
   and that floor stepped by the strata. Levels are whole blocks, so the water descends in one-block steps. A step of 4
   or more is a **fall** (`FALL`).
   - **The junction rule:** a tributary arrives at the level of the stream it joins.
   - **The conflict pass:** up to 10 passes lower any stretch that comes within reach of a lower channel, until no
     water can stand over a lower neighbour's bank. Then the running minimum is propagated again.
5. **Climate.**
   - **Temperature:** warmth by latitude, a 12–16 km gradient, cooled one band per 110 blocks of height.
   - **Rain:** carried from the west and wrung out by rising ground, measured on the land smoothed over about 220
     blocks. It refills only over open sea (more than 64 blocks from land), not over each sound it crosses, and is
     smoothed again over about 320 blocks before being ranked into vanilla's five humidity bands. Without these two
     changes, the sounds and fine erosion made humidity noise at 400-block scale (the mosaic test failed at 0.47).
   - **Continentalness:** taken from the distance to the sea.

### Layered rock (`tile::strata`)

Wherever a regional noise puts it (about half the land), the ground steps into beds 20–46 blocks thick. The beds dip
about 1.2% in a direction set per region and warp ±7 blocks over 500 blocks. Within each bed:

- **The bench** keeps 35% of the bed's rise as a gentle slope.
- **The wall** rises the other 65% (13–30 blocks) over the last 12% of the bed's span in the land as it was. That
  is a true wall, not a ramp.

The beds fade out within 16 blocks of sea level. The same function steps the stream's floor (step 4 above), so a
stream crosses a wall as a fall, with the walls on each side stepping with it. In the column, a bench may cut the
ground no more than 95% of the way down to the channel, and it raises dry ground only.

### The column (`mod.rs::column`)

The ground is built outward from the streams:

1. **Natural ground:** `Hs`, the eroded tile height, plus a ragged coast, plus sea cliffs where a noise puts them.
   Cliffs are 8–26 tall and drop straight into the water; beaches come only where the land is low.
2. **Cones:** soft-min with the stream cones. Each piece gives `level + rise(d)`:
   - 0 in the channel;
   - 0.15–1.1 over a floor 2 + 1.5·half wide;
   - then 1.1 + 1.4 a block for 8 blocks and 0.8 a block after that;
   - fading out between 50 and 60 blocks.
3. **Detail:** hummocks (2.5–5, period 14) and knolls (4–16, period 60), never more than 40% of the way down to the
   channel.
4. **Strata**, as above.
5. **The lip clamp:** dry ground stands at least as high as `lip − 0.5`, where `lip` is the highest channel level
   within half + 1.5. So no water stands over the ground beside it.
6. **A soft cap** from y 298 to 314.

### The engine (`terrain.rs`)

The density functions and the far terrain (`far_water`, the far-terrain hook) read the same `column()`. Streams are
narrower than the 4×8×4 density lattice, so **`fill_proto`** cuts them block by block as each chunk is generated:

- it sets the bed block (gravel, sand, clay, mud, dirt or coarse dirt) under the water;
- it fills water from the bed up to the level, whatever stood there;
- it clears 2 blocks of air over the water;
- it raises dry ground beside a stream up to the water's level with that ground's own top block;
- at a fall's lip, it marks the water for a fluid update so it pours.

The old Carve and Bank density fields are gone.

### Data `column()` exposes (hooks for the biome palette, which is out of scope here)

`Column` carries:

- `ground` (its elevation band follows from it);
- the five climate values: temperature, humidity, continentalness, erosion, weirdness;
- `to_water`: blocks to the nearest stream or sea, 0 on water;
- `slope` (blocks a block) and `aspect` (radians);
- for a stream: `water` (level, or `DRY`), `bottom`, `current`, and `bed` (a bed code: 0–7 as before, 8 dirt,
  9 coarse dirt).

Biomes and surface blocks should key off these. Nothing in the palette was changed.

## Measurements

These come from `ranges-preview measure <seed>` and `check <seed>` over tile 0 0:

- heights and distances are sampled every 4 blocks over the whole tile;
- slopes are taken at full resolution over six 512² land windows;
- the conventions are Eulyxian's (`g` = top ground + 1, numpy gradient, relief = max − min within 256 blocks).

Eulyxian's figures are the brief's. Its shares flatter than 0.15 and steeper than 2 are **unknown**: `mca.py` needs the
map's region files, and neither they nor `full.npz` are on this machine.

| Measure | Target | Eulyxian | 20261112 | 1 | 777 | 42 |
| --- | --- | --- | --- | --- | --- | --- |
| Distance to water, median | 30–70 | 45 | 54 | 54 | 53 | 54 |
| Distance to water, p90 | | 160 | 125 | 122 | 123 | 125 |
| Distance to sea, median / max | max < 1500 | 204 / 1200 | 247 / 1027 | 254 / 1009 | 251 / 1011 | 235 / 1072 |
| Slope, median | 0.35–0.7 | 0.50 | **0.00** | **0.00** | **0.00** | **0.00** |
| Slope p75 / p90 | | | 0.71 / 1.00 | 0.50 / 0.71 | 0.71 / 1.12 | 0.71 / 1.12 |
| Steeper than 1 | 12–30% | 20% | **8.5%** | **7.1%** | **10.3%** | **10.1%** |
| Flatter than 0.15 | compare | unknown | 55% | 68% | 54% | 58% |
| Steeper than 2 | compare | unknown | 3.2% | 3.3% | 5.6% | 4.9% |
| Relief within 256, median | 70–130 | 95 | 73 | 74 | **67** | 74 |
| Relief within 256, p90 | | 188 | 145 | 139 | 134 | 153 |
| Land height above sea, p50 / p90 / max | summits y 250–320 | 23 / 110 / 255 | 38 / 109 / 239 | 39 / 105 / 235 | 35 / 100 / 241 | 37 / 116 / 232 |
| Land share of tile | | 0.56 | 0.32 | 0.32 | 0.31 | 0.31 |

A land height of 239 above sea is ground at y 302. The highest column near spawn on 20261112 is y 297.

Height above sea by distance to water (median; Eulyxian / 20261112 / 777):

| Distance to water | Eulyxian | 20261112 | 777 | Share of our land |
| --- | --- | --- | --- | --- |
| 0–8 | 1 | 6 | 5 | 5% |
| 8–16 | 2 | 14 | 13 | 10% |
| 16–32 | 14 | 22 | 21 | 16% |
| 32–64 | 27 | 32 | 32 | 26% |
| 64–128 | 41 | 55 | 50 | 34% |
| 128–256 | 73 | 79 | 71 | 9% |

### Invariants

These were checked by `check` on all four seeds and by `tests/foundation.rs`:

| Invariant | 20261112 | 1 | 777 | 42 |
| --- | --- | --- | --- | --- |
| Channels | 11,198 | 11,134 | 11,004 | 10,943 |
| Channels that rise downstream | 0 | 0 | 0 | 0 |
| Channel points on a crest or over a summit | 0 of 100,866 | 0 of 100,901 | 0 of 98,653 | 0 of 97,544 |
| Water over the ground beside it | 0 of 21,768 | 0 of 18,372 | 0 of 16,842 | 0 of 17,644 |
| Spills into other channels | 0 | 0 | 0 | 0 |
| Falls (each where the profile steps, walls stepping with it) | 4,551 | 4,554 | 3,912 | 4,606 |
| Longest source to sea | 1,461 | 1,699 | 1,673 | 1,883 |
| Channel more than 42 below the map's ground (reported, not a violation) | 29 | 0 | 35 | 3 |

The last row counts places where a stream runs down into a neighbour's gorge, or where a strata step leaves the stream
deep below the map's coarse ground. They are real gorges, not water over a bank.

### Cost

| Measure | Value |
| --- | --- |
| Tile build | 2.7–3.2 s per tile (seven measurements over four seeds, 16-thread machine, otherwise idle). Earlier runs on a busy machine took 4.7–5.7 s. |
| Column cost | about 1.0 µs per column on 16 threads, about 16 µs of one thread's time |

## Unmet targets, and why

- **Slope median 0.00 (target 0.35–0.7) and steeper than 1 at 7–10% (target 12–30%).** About 55–68% of the land is
  flatter than 0.15. With the strata switched off it is still 47% (median 0.5, 5% steeper than 1). So most of the flat
  ground is broad, smooth slopes from the 32-block erosion between streams, not benches. Rounded to whole blocks, much
  of it reads as level. The strata add benches and walls (3–6% steeper than 2), but walls only cover a small share of
  the area. Eulyxian's 20% steeper than 1 probably comes from rough country at block scale, beyond its cliffs.
  - Things I tried: larger hummocks (2.5–5 at period 14, which helped 2 points); wider walls (worked, but walls
    become ramps); gentler benches (helped 4 points).
  - Next lever: rough, crag-like detail on the steeper hillsides, or a finer second erosion pass, not more noise
    everywhere.
- **Relief: 67 on seed 777** (target 70–130). The other seeds are 73–74, at the bottom of the band. Eulyxian is 95.
- **Height near water: 5–6 / 13–14 / 21–24 against Eulyxian's 1 / 2 / 14.** Eulyxian's streams mostly lie in lowland
  at sea level. Here, many streams are upland streams, and each cone's floor rises from them quickly.
- **Land share 0.31 of the tile, against 0.56.** The sounds and the distance-to-sea target (max about 1 km) take out
  more land than Eulyxian loses. Eulyxian also has bigger lowland plains.
- **Against the renders.** Ours has clear tiers across the massif. Eulyxian's mountains are more massive and its tiers
  less regular. Ours read more like contour terraces.
- **Not built:**
  - lakes in cliff-walled basins on benches, and alpine tarns (removed with the old lake and cirque layers);
  - stacks offshore (islets exist, stacks do not);
  - deltas;
  - desert arches. The joint fins went with `landform.rs`, so `arch.rs` finds sea arches only.
- **Eulyxian's flat and cliff shares are unknown** (see *Measurements*).

## Building

The preview crate's tests (`cargo test --release -- --include-ignored` in `ranges/tools/preview`) all pass. The tile
and column goldens were regenerated for this foundation.

To build the native mod, as `integration.md`:

```
python ranges/tools/build_native.py --out <S>/ranges.hnmod --bundle <S>/bundle
horizon-mixins apply --workspace horizon-native-work/src-fdc87ae --mods <S>/bundle --out horizon-native-work/stage-foundation
cargo build --offline --locked --profile fast -p horizon-client --bin horizon-client -p horizon-client-lib --bin horizon-ctl
```

- Run `cargo build` in `stage-foundation`, with `CARGO_TARGET_DIR` set to `horizon-native-work/stage-integration-target`.
- On Windows, `horizon-mixins apply` cannot replace an existing stage (E_ATOMIC_STAGE), so delete `stage-foundation`
  first.
- The pinned engine source is not touched.
- The binaries in `ranges-playtest-3/bin` are copies: playtest 2's binaries were never hard-linked, so reusing the
  target directory doesn't change them.

The playtest is in `ranges-playtest-3`: run `play.cmd`, then `go.cmd <place>`. The places are listed in its
`README.txt`.
