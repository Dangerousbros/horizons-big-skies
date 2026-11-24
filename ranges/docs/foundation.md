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
   - **The strandflat (cold country).** Where the sea-level temperature is under −0.05, fading in fully by −0.35,
     ground under 75 above the sea is reshaped: `h → h·r + (1 − r)·h³/75²`, with `r = 1 − 0.5·cold`. The slope at
     the shore is up to half as steep, and the difference is taken up before 75. The reshaping is monotonic and done
     before the flood fill and the streams, so summits are untouched and every channel is worked out on the
     reshaped land. It widens the cold country's usable lowland by about a quarter (see *Measurements*).
4. **Streams.** A channel starts wherever 14 cells (about 14,000 m²) drain together (9 before the playtest 5
   terrain pass, which cut the stream heads by about 38% and left the rivers as they were). Each channel is a chain of
   *pieces* resampled every 4 blocks. Its level is the running minimum downstream of three things: the lowest ground
   along and beside the line, that ground less its *incision* (2 + 2.5·ln(1 + area) + 0.16·height, up to 34 blocks),
   and that floor stepped by the strata. The lowest ground beside it is sampled 2, 7 and 14 blocks past its edge. Levels are whole blocks, so the water descends in one-block steps. A step of 4
   or more is a **fall** (`FALL`).
   - **The junction rule:** a tributary arrives at the level of the stream it joins.
   - **The conflict pass:** any stretch within 60 blocks (a cone's reach) of a lower channel comes down until it
     has 6 blocks of the land's own bank (`SIDE.0`) past its edge before the lower one's valley side begins, and the
     running minimum is propagated again. For a stream of another river (not downstream of it, nor joining it within
     6 pieces) the bank is 16 blocks (`SIDE.1`). The wide bank applies only between rivers: for a river's own pieces
     it brought each piece down to the next one's level in turn, and whole rivers down to the sea. The lower one's
     valley side includes its floodplain, at the width its current level gives it. It repeats until nothing changes, which takes about 37 passes; after the
     first, only samples within reach of one that changed are looked at again. So two channels never run close
     alongside at different levels: the higher comes down to join the lower, or stays a valley side away.
   - **The hierarchy:** width grows with the log of the catchment, `1 + 2.2·ln(cells/25)` blocks, to at most 12:
     trickles 1 wide, brooks 2–3, streams 4–6 and 2 deep, and the few largest catchments small rivers 7–12 wide and
     2–4 deep. Widths step up where a tributary joins.
   - **Falls and pools:** below a fall the next 3 pieces (12 blocks) are a plunge pool, a block wider each side and
     30% of the drop deeper (1–3 blocks). In the column, the wall the water falls over runs on beside the first piece
     below the fall (`NOTCH`, falls of 2 or more), so the fall is set back in a notch and its lip stands in the wall,
     not out over the lower valley. Streams 4 or more wide also get an occasional pool a block deeper (1 piece in 11).
   - **Mouths:** a channel that reaches the sea runs on out into it at sea level until the sea floor is 4 blocks down
     (at most 96 blocks), and stops where, once in the sea, the floor rises again (so it never crosses a bar or an
     inlet's far shore onto land). Over its last 24 + 6·half blocks it widens by up to 1 + 1.5·half blocks each side
     (an estuary for the larger). In the column, a **tidal inlet** cuts a mouth's channel on out to the sea, 48
     blocks past its last piece, down to y 61 (`INLET`). Since playtest 6 its banks rise a block a block from its
     edge, and it cuts only through low ground: in full under y 64.5, not at all over 68 (`INLET_BANK`,
     `INLET_LOW`). Before, it cut a sheer-walled box through whatever stood past the mouth, a headland or a cliff,
     as a square notch in the coast.
5. **Climate.**
   - **Temperature** is built from four fields. It is no longer the old 32 km sine, which held each family for
     5–10 km at its extremes.
     - **Latitude:** cold to warm over 12 km (Eulyxian's figure), evenly: a triangle wave of ±0.7, plus 0.16 to make
       up for the cooling of the land's typical height.
     - **The sea's moderation:** land by the sea is up to 35% nearer temperate, fading over 600 blocks inland.
     - **Districts:** a regional field of ±0.38·fbm at 1800 blocks.
     - **Lapse:** one unit per 230 blocks of height, about one of vanilla's bands per 70–80 blocks.

     The per-column mosaic noise on temperature dropped from 0.45 to 0.15, so the zones come from these fields
     rather than from scattered single biomes.
   - **Rain:** carried from the west and wrung out by rising ground, measured on the land smoothed over about 220
     blocks. It refills only over open sea (more than 64 blocks from land), not over each sound it crosses, and is
     smoothed again over about 320 blocks before being ranked into vanilla's five humidity bands. Without these two
     changes, the sounds and fine erosion made humidity noise at 400-block scale (the mosaic test failed at 0.47).
   - **Continentalness:** taken from the distance to the sea.

### Layered rock (`tile::strata`)

Wherever a regional noise puts it (about half the land), the ground steps into beds 22–54 blocks thick. The beds dip
about 1.2% in a direction set per region and warp ±7 blocks over 500 blocks (and ±4 over 150). Within each bed:

- **The bench** keeps 30–60% of the bed's rise as a gentle slope, by a noise over about 1400 blocks (it was 30%
  everywhere, and every summit in a bed was planed flat to its bench).
- **The wall** rises the other 70% (14–32 blocks) over the last 12% of the bed's span in the land as it was. That
  is a true wall, not a ramp.

The beds fade out within 16 blocks of sea level, and over the high summits (110–190 over the sea) in about half the
country (`SUMMIT_BEDS`), so there the mountains keep their peaks and rounded tops.

Two guards keep the steps from making pits (after playtest 5, whose sheer-walled pits 5–35 deep were strata):
- a dip in the detail steps the ground down no further than the smooth ground's own step less the dip (a few blocks
  of dip across a bed's edge had stepped it down a whole bed);
- a patch the beds' warp dips under a bed's edge, with at most two of the eight points 10–14 blocks about it in a
  bed as low (`Beds::lift`), is lifted onto the bench above. The same function steps the stream's floor (step 4 above), so a
stream crosses a wall as a fall, with the walls on each side stepping with it. In the column, a bench may cut the
ground no more than 95% of the way down to the channel, and it raises dry ground only, by at most a quarter of its
height over the channel (so it never stands a wall at the water's edge). Within 4 blocks of a channel's edge, both
limits are measured from that channel's own level, fading out over the next 10 blocks (`BANK_HOLD`). Any column within
a block and a half of water, past a piece's end too, is never cut below that water's level less half a block. So no
rock wall or hummock cuts a bank below the water it holds, and none steps the bank up as a wall.

### The column (`mod.rs::column`)

The ground is built outward from the streams:

1. **Natural ground:** `Hs`, the eroded tile height, plus a ragged coast, plus sea cliffs where a noise puts them
   (about half the coast's length is cliffed country, `CLIFFED`). Cliffs are 8–26 tall and stand up within a block
   or two of the waterline with water 3–4 deep at the foot. They are laid on after the strata. A cliff stands no higher
   than the land 24 and 48 blocks inland plus 1.5 (`CLIFF_BACK`), and comes down to the land behind between 14 and 40
   blocks in from the waterline (`CLIFF_DEPTH`), so a cliffed low coast is never a raised rim walling a hollow off
   behind it. Coves (where the shore's raggedness bites in) drop the cliffs for a pocket beach. A boulder shore
   (see `shore_kind`) has rocks up to 2.5 high on the beach and in the shallows. After playtest 6 the rocks are
   kept out from under a cliff, and in the water never stand above its surface. The cliff had been raised from the
   ground with the rocks on it, so it stood each rock in the shallows up to its own height: a palisade of white
   pillars along the coast and out in the water, with lone blocks offshore like debris. The ragged coast and the cliffs fade
   out within 4–24 blocks of a channel at sea level (`MOUTH_CLEAR`), so they never close a mouth. A stream meeting a
   cliffed coast cuts its notch down to the sea through it, except a small one (half width 1.6 or less) where the
   cliff noise is strong: that holds the level it has 24 blocks back out to the coast and falls into the sea
   (`HANG`; 6–11 a tile, 6–7 blocks high).
2. **Cones:** soft-min with the stream cones. Each piece gives `level + rise(d)`:
   - 0 in the channel;
   - 0.15–1.1 over a floor 2 + 1.5·half wide, plus a **floodplain** of up to 64 blocks beside the larger lowland
     rivers (half width 1.5–4.5 and up, level under 18–60 over the sea) where a noise over 1800 blocks gives one,
     on about two thirds of them (`PLAIN`): broad flat valley floors there, hill country to the water elsewhere.
     (From 40 blocks on about a third: the first terrain pass after playtest 5 had cut the flat ground, under 3°
     over 16 blocks, from 9% of the land to 6%, and the 256-block windows that mix flat, rolling and hilly ground
     from 31% to 19%. Wider plains on the small streams too, or fading out higher, won back all of it but only by
     dragging whole networks down to the sea's level inland; flatter strata benches won it back with twice the pits
     and half again the flat-topped summits; smoother rough regions won nothing.);
   - then 1.1 + 1.4 a block for 8 blocks and 0.8 a block after that;
   - fading out between 50 and 60 blocks.
3. **Detail:** hummocks (3.5–5.5, period 14) and knolls (4–22, period 60; their hollows a third as deep as their
   rises), times the land's **character** (0.3 in the smoothest country to 1.5 in the roughest, over regions about
   1100 blocks across, `ROUGH`), never more than 40% of the way down to the channel.
   - In rivers (3 or more wide), gravel or sand **bars** stand at the water's surface along the edges here and there.
   - A mouth's bed is sand, or gravel where a noise says.
4. **Strata**, as above.
5. **The lip clamp:** dry ground stands at least as high as `lip − 0.5`, where `lip` is the highest channel level
   within half + 1.5 of a piece the column lies beside (not past either end, where the column belongs to the water
   below a fall). With the rules above this is a backstop: on all four seeds it raises no bank column more than a
   block. `Column::raised` records how far it raised a column.
6. **A soft cap** from y 232 to 314 (`232 + 82·tanh((g − 232)/82)`). The old cap, 298 to 314, squeezed every
   summit over 298 into its top 16 blocks, so all of them came out at y 312–314.

**Plains and tablelands** (`PLAINS`, the relief pass after playtest 5; `tile.rs` `eased` and `calm`): a regional
field (fbm over about 1100 blocks, rising over −0.4 to −0.1) marks broad plains and tablelands several hundred blocks
to 1–2 km across, with rolling and rugged country between and gradual edges. It fades out on the high ground (the
country's broad rise 40–90 over the sea) and by the coast (50–150 blocks from it), so mountain cores, sea cliffs and
shores are as they were. On the tile's 32-block cells, where the field lies:

- the height is eased down toward a level a fifth of the way from the valley floors (the land's lowest within 4
  cells, smoothed over 6; the sea left out) to the broad rise: lowland plains on the low ground, level tablelands on
  the middle ground;
- never more than `PLAINS_DROP` (20 blocks): a hill standing higher over the plain keeps its top and its detail,
  lowered by that, so the country keeps its relief (relief within 256, median 70+ on 20261112);
- never under a fan falling 0.3 a block from each channel cell (`PLAINS_FAN`), so a stream coming down onto the plain
  is never left standing on a ridge;
- the result has its hollows filled to their spill, as the map's own are: no closed bowls.

`calm` is how much of a plain each cell is (0 on a hill the drop cap left standing). In the column, the natural
ground is lifted from `eased` instead of `Hs`, and the hummocks, knolls, the landforms' fine roughness and the
shore's raggedness inland are damped by up to 90% of `calm`. Within `REACH` of a channel the ground is held over a
floor falling from each piece's level (0.03 a block, plus 0.02·(out − 16)² beyond 16 blocks out), so the streams'
levels, which come from the unchanged map, are never left over their banks. The rivers, stream heads and the cones
are as before; only the ground between them is lowered.

**Glacial troughs and fjords** (`glacial_troughs`, after playtest 6, where the cold massifs read as one plateau going
on for ever; `RANGES_LANDFORMS=-troughs` turns them off). On the tile, after the heights are scaled and before the
sea is drawn:

- **Ice** gathers on land colder than −0.2 at its own height (in full by −0.45) and 20–60 over the sea, and runs
  down the map's drainage like water. Each cell warmer than −0.1 keeps 94% of what comes down (all of it melts by
  0.25), so a glacier ends some way into warm country (`ICE`, `MELT`).
- **The floor** is the valley's own less up to 100 blocks as the ice grows from 4 to 60 cells of source (`TROUGH`).
  It never rises downstream and falls at least 0.004 a block (`TROUGH_FALL`). It runs on past where the ice melts,
  down to the land's own valley, so no trough ends in a dam. Its lowest is 30 over the sea plus 0.004 a block of the
  way to the sea. That keeps it over the band where the shore's raggedness acts: at 4, the floors had held the
  coast's ±11-block noise far inland, as hollows.
- **Fjords:** a trough fed by 150+ cells of ice (in full by 300) comes down to 14 under the sea within 700 blocks of
  it, fading out by 1400 (`FJORD`). The sea comes in.
- **The U:** each floor cell lowers the land around it to a floor 28–80 blocks in half width (with the ice), then
  walls rising 0.35 a block plus e²/80 (`WALL`), up to the land as it was. The straight rise eases in over a cell
  (0.35 e²/(e + 32)): with a kink where it left a level floor, the columns' bicubic dug a gutter about 2 deep
  along the wall's foot.
- `Tile::trough` marks the floors, in full within the half width and fading over 64 blocks up the walls
  (`FLOOR_FADE`). The strata fade out there: the beds' wandering edges across a floor near level for a kilometre
  had closed off dry hollows.
- The crags' steps down are a third as deep as their steps up (`CRAG_CUT`, landform.rs). The map's 32-block cells
  read steep across a narrow trough whose floor stands level, and full-depth steps cut hollows into it.

The cold high ground (120+ over the sea) stays as high, but is cut into pieces, and every part of the cold mountain
land is within reach of a deep floor (status.md, *Valleys, deserts and coast after playtest 6*).

### The engine (`terrain.rs`)

The density functions and the far terrain (`far_water`, the far-terrain hook) read the same `column()`. Streams are
narrower than the 4×8×4 density lattice, so **`fill_proto`** cuts them block by block as each chunk is generated:

- it sets the bed block (gravel, sand, clay, mud, dirt or coarse dirt) under the water;
- it fills water from the bed up to the level, whatever stood there;
- it clears 2 blocks of air over the water;
- it makes dry ground beside a stream up to the water's level with that ground's own top block, only where the
  lattice left it 1–2 blocks under (`BANK_FILL`; it was 8). It only evens out the lattice. It never builds a bank:
  the terrain holds every channel in ground at its level. The old 8-block reach is what built the one-block
  "aqueduct" fins in playtest 4;
- at a fall's lip, it marks the water for a fluid update so it pours;
- it fills **shallow sea** (map ground 50–63, no stream water) up to y 62 itself (`water_span`, `SHALLOW_SEA`).
  Vanilla's aquifers take the sea's level only where the surface lies about 8 or more under it, and left ground just
  under the sea as dry hollows behind the beach, which cut streams off from the sea.

The density is vanilla's `final_density` with `offset = (ground − 128)/128`, but vanilla's 3D noise, divided by its
`factor`, moved the game's ground off `column()`: 4–8 blocks up along the coast (so mouths at ground 59 came out as
grass at 63–69) and 0–5 inland. `factor` is now `max(vanilla's, calm)`. **`calm`** is 32 within 6–20 blocks of
water and on low coast (ground under 66–76), and 0 elsewhere, so the drift falls under a block where the streams
and the sea meet the land, and the uplands keep vanilla's roughness. At 8 the coast still stood 3 blocks high.
`far_water` reads the same column and `water_span`, so far terrain shows the same water.

**The cover over the caves** (after playtest 5's great pits): vanilla switches between its near-surface density and
its big caves (cheese) where `sloped_cheese` passes 1.5625. With vanilla's factor of about 4 that lies some 12 blocks
down; with the calm factor of 32 it came up to under 2 blocks, so the caves opened to the sky in pits tens of blocks
deep and wide under the banks and the low coast, with the streams pouring in. The switch now reads
`min(sloped_cheese, cover)`, where **`cover`** is the depth under the map's ground on the same scale (1.5625 at
`COVER` = 12 blocks down): no big cave comes within 12 blocks of the map's surface anywhere, whatever the factor.
Vanilla's cave entrances (its `5 * entrances` in the near-surface density) then made most of the openings left:
shafts 20 or more blocks deep and several wide out of flat ground under a crust a block or two thick. The
near-surface density now has a **throat** added under the map's ground (`THROAT` = 1.0, from nothing 2 blocks down
to full 4 down, gone `COVER` blocks down), so an entrance breaks through only where its noise is strongest: on a
hillside, where the cave meets the slope sideways, or as a narrow mouth. The top 2 blocks are left alone so the
surface keeps its height (the throat at the surface itself raised the ground a block on average); filling the
noise's dips 2+ under the map's ground, it still lifts the ground some 0.3 on average. It fades out within 2-6
blocks of water (`THROAT_FADE`): the engine interpolates its density over 4-block cells, and a high bank's throat
spilled a block-thick lid of stone and sand over the stream beside it (`pit_probe`'s *lids*: over water 52 / 57 with
the throat everywhere, 40 / 51 without it, 45 / 51 faded). By the water the cover alone keeps the caves shut.
On gentle ground it is twice as strong (`THROAT_FLAT`: map slope under 0.1, fading out by 0.4): the plains lower the
ground toward vanilla's caves, and there an entrance is a shaft out of open ground, on a slope a mouth in the
hillside (large openings on the flat 17 / 14 without it, 9 / 7 with it; 8 / 11 before the plains).

`fill_proto` also plugs a gap deeper than its reach (48) under or beside water: the water's floor is laid `SEAL` (6)
blocks deep over it, so no stream or sea runs over a shaft.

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
| Distance to water, median | 30–70 | 45 | 53 | 54 | 52 | 54 |
| Distance to water, p90 | | 160 | 125 | 122 | 123 | 125 |
| Distance to sea, median / max | max < 1500 | 204 / 1200 | 246 / 1026 | 253 / 1009 | 248 / 1011 | 234 / 1065 |
| Slope, median | 0.35–0.7 | 0.50 | **0.00** | **0.00** | **0.00** | **0.00** |
| Slope p75 / p90 | | | 0.71 / 1.00 | 0.50 / 0.71 | 0.71 / 1.12 | 0.71 / 1.12 |
| Steeper than 1 | 12–30% | 20% | **8.5%** | **7.1%** | **10.3%** | **10.1%** |
| Flatter than 0.15 | compare | unknown | 55% | 68% | 54% | 58% |
| Steeper than 2 | compare | unknown | 3.2% | 3.3% | 5.6% | 4.9% |
| Relief within 256, median | 70–130 | 95 | 73 | 74 | **66** | 73 |
| Relief within 256, p90 | | 188 | 145 | 139 | 134 | 153 |
| Land height above sea, p50 / p90 / max | summits y 250–320 | 23 / 110 / 255 | 36 / 109 / 239 | 38 / 105 / 235 | 33 / 100 / 241 | 35 / 116 / 232 |
| Land share of tile | | 0.56 | 0.32 | 0.32 | 0.31 | 0.31 |

A land height of 239 above sea is ground at y 302. The highest column near spawn on 20261112 is y 297.

Height above sea by distance to water (median; Eulyxian / 20261112 / 777). This table was measured before the cold strandflat, which lowers the cold coasts' ground and so the near-water bins slightly:

| Distance to water | Eulyxian | 20261112 | 777 | Share of our land |
| --- | --- | --- | --- | --- |
| 0–8 | 1 | 6 | 5 | 5% |
| 8–16 | 2 | 14 | 13 | 10% |
| 16–32 | 14 | 22 | 21 | 16% |
| 32–64 | 27 | 32 | 32 | 26% |
| 64–128 | 41 | 55 | 50 | 34% |
| 128–256 | 73 | 79 | 71 | 9% |

### Climate zones and cold lowland

After the first playtest, two things changed: climate zones were made smaller, and cold coasts were given broader
low ground. These figures come from `measure`.

- Temperature classes are vanilla's five bands: frozen, cold, temperate, warm, hot.
- Families group them: cold (frozen or cold), temperate, and warm (warm or hot).
- Reach is a land point's distance to the nearest land column of another class or family. It is measured every 32
  blocks over a square three tiles (49 km) across.
- "Before" is commit 5bb92e4, measured with the same code.

**Reach to another temperature class**, median / p90 in blocks:

| Seed | Before | After |
| --- | --- | --- |
| 20261112 | 192 / 1754 | 128 / 358 |
| 1 | 224 / 2228 | 128 / 345 |
| 777 | 192 / 1984 | 128 / 340 |
| 42 | 192 / 1847 | 128 / 358 |

**Reach to another family**, median / p90, and the share of land farther than 1.5 km:

| Seed | Before | After |
| --- | --- | --- |
| 20261112 | 769 / 3368, 36% | 231 / 1028, 4.7% |
| 1 | 1105 / 3890, 44% | 205 / 921, 2.5% |
| 777 | 870 / 3735, 39% | 215 / 862, 2.1% |
| 42 | 911 / 3648, 39% | 215 / 866, 2.7% |

**Reach from warm-family land to another family**, median / p90:

| Seed | Before | After |
| --- | --- | --- |
| 20261112 | 608 / 2204 | 401 / 1645 |
| 1 | 1033 / 3132 | 295 / 1206 |
| 777 | 802 / 2474 | 302 / 1163 |
| 42 | 847 / 2787 | 288 / 1175 |

**Land by class** (frozen / cold / temperate / warm / hot, %):

| Seed | Before | After |
| --- | --- | --- |
| 20261112 | 36 / 13 / 16 / 20 / 16 | 14 / 24 / 29 / 28 / 5 |
| 1 | 39 / 13 / 16 / 16 / 17 | 15 / 23 / 33 / 26 / 4 |
| 777 | 36 / 14 / 17 / 16 / 17 | 13 / 25 / 32 / 26 / 4 |
| 42 | 36 / 14 / 14 / 18 / 18 | 14 / 24 / 33 / 26 / 4 |

**Cold land's usable lowland:** the share of land colder than −0.15 that is under 25 above the sea with a slope under
0.3. To isolate the landform, "before" here is the new climate with the strandflat switched off. (With the old climate
the cold set was different, about half of all land, and the share was 33–36%.)

| Seed | Without strandflat | With strandflat | Change |
| --- | --- | --- | --- |
| 20261112 | 24.6% | 30.9% | +26% |
| 1 | 21.1% | 26.6% | +26% |
| 777 | 23.5% | 29.6% | +26% |
| 42 | 23.8% | 31.0% | +30% |

Summits are unchanged (max 239 / 235 / 241 / 232 above sea, with or without it), and the drainage invariants below
still hold.

### Invariants

These were checked by `check` on all four seeds and by `tests/foundation.rs`:

| Invariant | 20261112 | 1 | 777 | 42 |
| --- | --- | --- | --- | --- |
| Channels | 11,209 | 11,120 | 10,993 | 10,920 |
| Channels that rise downstream | 0 | 0 | 0 | 0 |
| Channel points on a crest or over a summit | 0 of 98,198 | 0 of 98,274 | 0 of 96,007 | 0 of 94,959 |
| Water over the ground beside it | 0 of 29,994 | 0 of 33,042 | 0 of 33,372 | 0 of 24,427 |
| Spills into other channels | 0 | 0 | 0 | 0 |
| Falls (each where the profile steps, walls stepping with it) | 5,567 | 5,473 | 4,681 | 5,541 |
| Longest source to sea | 1,488 | 1,711 | 1,747 | 1,947 |
| Channel more than 42 below the map's ground (reported, not a violation) | 255 | 411 | 407 | 839 |

The last row counts places where a stream runs down into a neighbour's gorge, or where a strata step leaves the stream
deep below the map's coarse ground. They are real gorges, not water over a bank. It rose from 0–35 when the conflict
pass began to reach 60 blocks (a whole valley side) instead of 32: a stream perched on the side of a deeper valley now
comes down into it rather than running along above it.

### The streams' form (`streams`, `tests/streams.rs`)

Playtest 4 showed streams carried on one-block dirt fins above a lower channel, falls off free-standing lips, all
streams about the same size, and mouths that stopped short of the sea. `ranges-preview streams SEED...` measures the
tile at the origin:

- **Banks:** at the middle of every piece, across it and out to 4 blocks past each edge, the land's own ground (less
  anything the lip clamp raised) must not lie more than a block under the water, unless it is that channel's own
  water, water it joins or that joins it, lower water, or the sea at a mouth. Under it on one side counts as a side;
  on both is a **fin**.
- **Raised:** bank columns the lip clamp raised more than a block.
- **Ridges:** bank columns whose surface stands more than 1.5 over both neighbours across the bank.
- **Close pairs:** pieces of different channels within 10 blocks whose levels differ by more than 2.
- **Blocked mouths:** channels into the sea with no path of sea-level water (stream water up to 64.5, or ground under
  63) from their last water to open sea (ground under 60, or sea-level water running on past 200 blocks).
- **Widths** by share of channel length.

| Seed | Sides | Fins | Raised > 1 | Ridges | Close pairs | Blocked mouths |
| --- | --- | --- | --- | --- | --- | --- |
| 20261112, before | 237 | 1 | 1,370 | — | 350 | 12 of 927 |
| 20261112, after | 0 | 0 | 0 | 760 | 0 | 0 of 927 |
| 1, before | 216 | 0 | 1,288 | — | 296 | 11 of 854 |
| 1, after | 0 | 0 | 0 | 853 | 0 | 0 of 854 |
| 777, before | 251 | 0 | 1,124 | — | 250 | 29 of 896 |
| 777, after | 1 | 0 | 0 | 674 | 0 | 3 of 896 |
| 42, before | 197 | 3 | 1,273 | — | 254 | 19 of 933 |
| 42, after | 0 | 0 | 0 | 751 | 0 | 0 of 933 |

Each tile checks about 110,000–119,000 pieces and 800,000–830,000 bank columns.

- **Before** is the merged branch at the start of this round. The ridge detector came later. Partway through it
  counted 1,363 ridges on 20261112, almost all lip-clamp pillars. The mouth test then counted any shallow bay over
  200 blocks across as blocked; the "running on past 200 blocks" rule came later, so the before counts are a little
  high.
- **Fins in the game:** fins at block scale came mostly from `fill_proto`, which raised ground up to 8 blocks to the
  water. That is now 2 blocks, and the terrain needs no raising (raised > 1 is 0).
- **In the game** (seed 20261112, five 64-block boxes read block by block through `horizon-ctl`). "Over lower ground"
  is a dry column beside stream water lying more than a block under it; "one-block walls" are a dry column at least
  at the water's level standing more than 2 over the next column out:

  | Build | Stream water columns | Over lower ground | One-block walls |
  | --- | --- | --- | --- |
  | Playtest 4 | 641 | 129 (20%) | 53 |
  | This round | 2,305 | 170 (7%; mostly flowing water down cascades) | 8 |

  One box (257 −103) loaded only 697 of its 4,096 columns in the second run.
- **Mouths in the game:** the three checked mouths (−159 −4, −190 −35, 281 261) all meet sea-level water. Before
  the `calm` factor and the shallow-sea fill, the first two ended in dry grass at 62–64.
- **Screenshots** of a junction at grade (−144 81 −444), a fall into a plunge pool in a rock notch (289 89 −71), a
  small river (−232 70 −365) and the three mouths were taken in the running game.
- **The ridges left** (0.08–0.1% of bank columns) are single columns at a rock bench's edge a few blocks from the
  water, or the wall beside a fall's lip where the valley below opens out on the outside of a bend. They stand 1.5–5
  over their neighbours. The notch removes most of them but not where the lower valley is shaped by a different
  piece's cone.
- **Seed 777's 3 blocked mouths** are three streams that end in one sea-level lagoon of about 3,800 columns. The
  coast's raggedness raised a barrier of ground at 63–64 between the lagoon and the open bay. The water meets
  sea-level water, but the lagoon is closed.

Width by share of channel length, before → after (seed 20261112; the others are within 2 points):

| Width | Before | After | Mean depth after |
| --- | --- | --- | --- |
| 1 (trickles) | 64.0% | 46.1% | 1 |
| 2 | 33.3% | 11.1% | 1 |
| 3 | 2.6% | 18.1% | 1.7 |
| 4–6 (streams) | 0% | 20.0% | 2 |
| 7–12 (small rivers) | 0% | 4.1% | 2.2 (2–4) |
| over 12 (estuaries) | 0% | 0.7% | 2.2 |

The dense net of small streams is kept: there are still about 11,000 channels per tile.

### Cost

| Measure | Value |
| --- | --- |
| Tile build | 2.7–3.2 s per tile before the stream round (seven measurements over four seeds, 16-thread machine, otherwise idle). After it, the preview process that builds one tile takes 3.8–5.3 s over the four seeds. The conflict pass's 60-block reach and its ~37 passes add about 1.3 s even with the work split across threads and later passes looking only near what changed. |
| Column cost | about 1.0 µs per column on 16 threads, about 16 µs of one thread's time (about 27 µs with the game open) |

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
- **Streams:** 674–853 ridges per tile and seed 777's lagoon mouths (see *The streams' form*). A stream meeting a sea
  cliff runs to the sea through a gap in the cliff, cut to sea level, not over it as a fall. The cliffs exist only in
  the column, not in the tile's profile, so there is no lip to fall from.
- **Exposed faces** beside streams are now low (banks within a block of the water). The block choice on faces is the
  surface rules' and the ecology's, which this round did not touch.
- **Warm land on seed 20261112 still reaches another family at p90 1.6 km** (1.2 km on the other seeds). The warm
  family spans vanilla's 0.2–1 against temperate's 0.35-wide band, so it is the widest. Stronger districts or lapse
  shrink it further, but the mosaic test (`climate_has_a_mosaic_within_its_zones`, under 0.4 change over 400 blocks)
  then fails at 0.40–0.43.
- **Hot land (desert in vanilla's table) is now 4–5% of land, against 16–18% before.** Lapse and the sea's
  moderation hold most warm country under 0.55. Raising the warm offset to 0.21 brings it back to 6–8%, but pushes
  warm land's family reach to p90 1.85 km, so I left it at 0.16. Frozen land fell from 36–39% to 13–15%.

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
