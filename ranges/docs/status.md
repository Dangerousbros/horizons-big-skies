# Ranges: where every measure stands (after stage 6, with the tree species)

One table of every measure in `foundation.md`, `palette-ground.md`, `trees.md`, `plants.md` and `landforms.md`, at
stage 6. Each row gives the target, Eulyxian's value and the current value on the four test seeds (20261112, 42, 777,
1). Where a measure is taken on one seed only (the headless probes), the value sits under 20261112.

How each was taken:
- **Tile measures** come from `ranges-preview measure` (every 4 blocks over the middle of tile 0 0).
- **Streams** come from `ranges-preview streams`, and **landforms** from `ranges-preview landforms`.
- **Ground, plants, trees and cost** come from the headless probes in the game's own generator, seed 20261112
  (`ground_probe` over 22 squares, `tree_probe` over 6 squares and 1536 decorated chunks).
- **Biome numbers** are stage 1's (`ranges-preview tile`); stage 6 did not change the palette.

**Bold** marks a value outside its target.

## Shape and drainage (foundation.md, landforms.md)

| Measure | Target | Eulyxian | 20261112 | 42 | 777 | 1 |
|---|---|---|---|---|---|---|
| Distance to water, median / p90 | 30–70 | 45 / 160 | 52 / 121 | 52 / 120 | 49 / 117 | 52 / 118 |
| Land to sea, median / max | max < 1500 | 204 / 1200 | 251 / 1026 | 238 / 1064 | 253 / 1012 | 258 / 1012 |
| Slope, median | 0.5 (stage 6 brief; foundation 0.35–0.7) | 0.50 | 0.50 | 0.50 | 0.50 | 0.50 |
| Steeper than 1 | 15–25% (stage 6 brief) | 20% | 19.4% | 17.8% | 23.6% | **12.7%** |
| Flatter than 0.15 | compare | unknown | 32.8% | 38.6% | 29.8% | 49.0% |
| Steeper than 2 | compare | unknown | 6.3% | 7.9% | 9.7% | 5.8% |
| Relief within 256, median | 80–100 (stage 6 brief; foundation 70–130) | 95 | 90 | 90 | 80 | 92 |
| Relief within 256, p90 | | 188 | 185 | 197 | 169 | 174 |
| Land height above sea, max | summits y 250–320 | 255 | 251 | 251 | 251 | 251 |
| Height over water at 0–8 / 8–16 / 16–32 blocks | Eulyxian's | 1 / 2 / 14 | **5 / 11 / 19** | **5 / 11 / 18** | **5 / 11 / 18** | **6 / 12 / 22** |
| Land share of the tile | | 0.56 | **0.31** | **0.31** | **0.31** | **0.32** |
| Cold land low and gentle (under 25 over the sea, slope < 0.3) | keep (stage 6) | | 31.0% | 31.3% | 30.0% | 26.9% |
| Channels that rise downstream, on a crest, spill, or stand over the ground | 0 | | 0 | 0 | 0 | 0 |
| Stream fins / bank columns raised > 1 by the lip clamp | 0 / 0 | | 0 / 0 | 0 / 0 | 0 / 0 | 0 / 0 |
| Land under the water beside a piece, one side (of ~800k bank columns) | 0 | | 0 | 0 | 0 | 0 |
| Bank ridges (`streams`) | under the test's limit | | 565 | 579 | 453 | 560 |
| Mouths blocked from the sea | 0 | | 0 of 927 | 0 of 933 | 0 of 896 | 0 of 854 |

## Biomes (palette-ground.md, stage 1)

| Measure | Target | Eulyxian | 20261112 | 42 | 777 | 1 |
|---|---|---|---|---|---|---|
| Biome run along a line, median (smoothed) | 60–150 | 80 | 64 | 60 | 68 | 64 |
| Biome run, p90 (smoothed) | < 450 | 336 | 240 | 228 | 236 | 232 |
| Distinct biomes on a tile's land | ≥ 30 | – | 45 | 47 | 44 | 44 |
| Family reach, warm land p90 | | | **1646** | 1177 | 1165 | 1208 |

## Ground (palette-ground.md, plants.md; ground_probe, seed 20261112)

| Measure | Target | Eulyxian | Stage 5 | Stage 6 |
|---|---|---|---|---|
| Grass block share of land | 30–40% | 33% | 34.8% | **28.3%** |
| Snow | | 9% | 20.2% | 10.0% |
| Stone (and other bare rock) | | 11% (+ others) | 5.2% | 14.7% (+ 8.7% andesite, diorite, calcite, deepslate, tuff, granite) |
| Gravel | | 9% | 3.0% | 10.2% |
| Coarse dirt | | 4% | 9.4% | 10.0% |
| Sand (and red sand) | | 8% | 8.1% | **2.9%** |
| Moss | | 2.4% | 0.4% | 1.9% |
| Mud | | 3.6% | 0.3% | **under 0.2%** |
| Podzol | | low | 10.7% | 1.0% |
| Ground blocks over 3% of a 64-square, median | 5 | | 5 | 6 |
| Squares with only one such block | none | | 0 | 0 |
| Snow share of a frozen square, max / median | max < 75%, median < 60% (stage 6) | | 51–93% | 44% / under 40% (6 frozen squares; four have rock or gravel as their commonest top) |

The sand share fell because the squares the probe picks moved off the coast when the shape changed (22 squares,
not 24). It was not a cut.

## Plants (plants.md, landforms.md; ground_probe)

| Measure | Target | Eulyxian | Stage 5 | Stage 6 |
|---|---|---|---|---|
| Plant-topped land | 21–25% | 23% | 21.2% | **18.9%** |
| Distinct plants per 64-square, p10 / median / p90 | median ≥ 8, p90 ≥ 14 | 3 / 10 / 19 | – / – / 14 | 6 / 11 / 15 |
| Tall grass | 2–3% | 2.7% | 2.5% | 2.2% |
| Dry grasses in savanna and badlands | ~2% | 2% | 2.4% | 2.6% |
| Short grass | | 12% | | 10.8% |
| Fern | | 2% | | 1.5% |
| Common flowers (dandelion, poppy, cornflower, oxeye, bluet, orange tulip), each | ~0.1% | ~0.1% | 0.12–0.36% | 0.09–0.24% |

## Trees (trees.md; tree_probe)

| Measure | Target | Eulyxian | Stage 5 | Stage 6 |
|---|---|---|---|---|
| Canopy share of land | ~9% | ~9% | 9.7% | 7.1% |
| Canopy clump size, median / p90 / p99 | | 6 / 56 / ~500 | 7 / 60 / 402 | 7 / 50 / 192 |
| Leaf species per 64-square: one / two / three or more | 50 / 25 / 25 | 50 / 25 / 25 | 43 / 38 / 19 | **29 / 49 / 22** |
| Spruce height p10 / p50 / p90 / p99 | Eulyxian's | 1 / 3 / 16 / 31 | 3 / 7 / 15 / 25 | 3 / **6** / 13 / 23 |
| Oak height p50 | 7 | 2 / 7 / 11 / 15 | 4 | **4** |
| Acacia p10 / p50 / p90 / p99 | Eulyxian's | 1 / 4 / 12 / 23 | 3 / 7 / 10 / 13 | 2 / 6 / 14 / **18** |
| Cherry p50 | 14 | 14 | 9 | not in the probe's squares |
| Pale oak p99 | 16 | 16 | 25 | not in the probe's squares |
| Mangrove p50 / p99 | 21 / 48 | 21 / 48 | 15 / 39 | not in the probe's squares |
| Fallen logs / stumps per ha | "common" | | 1.6 / 9.8 | 1.5 / 10.9 |
| Distinct forms per wooded 256-square | ≥ 12 | | 13–46 | 13–37 |

The species-mix and spruce rows come from the probe's six squares. Those squares moved with the shape change, so
the stage 5 and stage 6 columns aren't the same ground. Why the mix missed is under **Shortfalls**.

## Landforms (landforms.md)

| Measure | Target | 20261112 | 42 | 777 | 1 |
|---|---|---|---|---|---|
| Nearest notable thing, median / p90 | median < 200 | 74 / 136 | 72 / 138 | 73 / 139 | 70 / 133 |
| Nearest landmark (arch, fall of 10+), median / p90 | p90 < 800 | 260 / 477 | 263 / 494 | 270 / 537 | 247 / 439 |
| Natural bridges | rare landmarks | 6 | 5 | 4 | 5 |
| Mesas | dry country | 11 | 12 | 13 | 15 |
| Alcove floor, km² / share open | | 0.091 / 83% | 0.118 / 81% | 0.074 / 77% | 0.102 / 79% |
| Sea caves, km² | | 0.013 | 0.024 | 0.021 | 0.024 |
| River fans | | 27 | 22 | 16 | 22 |
| Sand spits | | 4 | 1 | 3 | **0** |
| Ox-bows | | 8 | 10 | 10 | 16 |
| Outcrops / erratics / boulder fields per km² (stage 5: 0 / 8.8–10.1 / 9.2–9.9) | rebalanced (stage 6) | 4.6 / 4.0 / 3.9 | 3.5 / 3.9 / 4.2 | 4.0 / 3.9 / 3.8 | 4.7 / 4.3 / 4.7 |

## Cost (tree_probe, 1536 decorated chunks, `cost6.sh`)

| Build | Idle run A (two rounds) | Final run B (two rounds) |
|---|---|---|
| Everything on | 83.1, 79.9 | 77.8, 78.9 |
| `RANGES_LANDFORMS=off` | 76.4, 67.7 | 72.2, 73.6 |
| `RANGES_GROUND=off` | 76.3, 69.7 | 75.5, 73.8 |
| Everything off (the foundation alone) | 73.7, 68.1 | 71.2, 79.0 |
| **On over off** | **+13 to +17%** | **+9%** (round 1; round 2 is noise) |

All figures are ms a decorated chunk. The budget is +25%; stage 5 was +9%.

The machine's spread between rounds is 5–8 ms, so each part's share is rough:
- the landforms (undercuts, mesas, fans, ox-bows, spits) cost about 5–7 ms;
- the ground and snow cost 2–4 ms (the snowfield reads four neighbour columns for convexity);
- the trees and plants cost about 1 ms.

The probe's own one-off runs, taken while other jobs were running, read 86–137 ms and aren't comparable.

## Not verified in game (paused by James)

Nothing from stage 6 was seen in game. In particular:
- **Rock:** the undercuts (alcoves, shallow caves, sea caves) as rock over air; natural bridges; slot gorges;
  mesas; outcrops.
- **Coast:** coves, spits, river fans, the tidal inlets (seed 777's opened lagoon).
- **Water:** stepped cascades and the wider plunge pools; ox-bows.
- **Cold:** the scoured snowfields, rock bands and the thaw's wider reach.
- **Elsewhere:** the variety fixes (dunes, strata walls, grove sizes); the uplift and hummock changes; the far
  terrain's view of all of it (the far terrain doesn't draw the undercuts).
- **Earlier stages:** the items `landforms.md` lists from stage 5 are still unverified.

## Shortfalls

- **Seed 1 is flatter than the rest.** It has 12.7% steeper than 1 (target 15–25%) and 49% flatter than 0.15. Its
  slope median reaches 0.5 only just.
- **Species mix: 29 / 49 / 22 against 50 / 25 / 25.** Narrower secondary bands didn't move it. Even with no
  secondary woods at all it stayed at 34 / 48. Two-species squares come from the stock (vanilla) features: the
  jungle's stock trees put oak leaves on jungle logs, and the birch-and-oak stock mixes two woods. Replacing those
  stock features with Ranges' own forms is the lever, and wasn't done.
- **Spruce p50 is 6 against Eulyxian's 3.** Fewer tall spruce brought it down from 7 and the p90 from 15 to 13, but
  the stock taiga spruces hold the median up.
- **Oak p50 is 4** (unchanged; see `trees.md`).
- **Acacia's tall tail is p99 18 against 23** (stage 5: 13).
- **Cherry, mangrove and pale oak are unmeasured.** The probe's six squares moved with the shape change, and none of
  them holds these trees.
- **Plant-topped land is 18.9%** (target 21–25%). The barer, scoured snowfields and higher rock take land from plants.
- **Grass block share is 28.3%,** under 30%, for the same reason.
- **Mud and sand are low** (see the ground table).
- **Height near water is far over Eulyxian's,** and the **land share is 0.31** against 0.56 (`foundation.md`).
- **The summits' cap of y 314 holds every seed at a 251 maximum.** Eulyxian reaches 255.
- **No stream falls into the sea at a sea cliff.** The cliffs are made in the column, not in the tile's stream
  profile, so a stream has no lip to fall from. Doing it means changing the stream levels; it was cut.
- **No ice on shaded stream margins.** Cut.
- **Spits are few** (0–3 a seed). They need a low coast facing land within 70 blocks, and few inlets qualify.
- **About 20% of alcoves are enclosed,** with no column within 16 blocks lower than their floor.
- **The ground cover's patch noise has one scale everywhere** (period 14). It was left so as not to move the
  measured ground shares (see the variety audit in `landforms.md`).
- **Stream bank ridges are up** (453–579 a tile, from 153–194 at stage 5; stage 4 had 674–853). They are still
  within the test's limit. They come from:
  - the bank hold's new flat shelf, which keeps land within 4 blocks of the water from standing under it;
  - the relief rise;
  - the slot gorges' sheer sides.

## Water fixes after playtest 5 (four bugs James found)

Measured headless with `tools/probe/water_probe.rs`: decorated chunks (each generated 3x3 with its neighbours) on
coasts, at stream mouths and along rivers, 1216 chunks on seed 20261112 and 1213 on seed 777, before (b8ecf62) and
after, with the same probe.

| Check | 20261112 before | after | 777 before | after |
|---|---|---|---|---|
| Sea floor with air within 6 blocks under it (sea columns) | 58103 | 109 | 62911 | 154 |
| Loose sea water (air or a plant beside or under it) | 45860 | 139 | 50656 | 186 |
| Loose stream water (falls' lips left out) | 11742 | 784 | 10140 | 520 |
| Water's surface over dry ground beside it (columns) | 3438 | 420 | 2948 | 296 |
| Channel's bank 2+ over the water where the map has it 1 or less | 1257 | 37 | 1390 | 54 |
| Wood / leaves / plants in a stream's water or on its bed | 99 / 194 / 368 | 11 / 0 / 0 | 113 / 106 / 338 | 9 / 0 / 0 |
| Stream bed strip out at sea (bed block the sea floor beside lacks) | 198 | 49 | 70 | 6 |

- Cause of 1 and 4: the density's 4-block lattice and vanilla's caves left the blocks up to 7 under the map near the
  water, and vanilla's aquifers flood caves only under deep sea, so the shallow sea's water was laid over grass and
  air. `fill_proto` now makes the ground up to the map's height within 3 blocks of water and 32 of the sea, fills
  the sea from its floor to its level and clears the lattice's ground over it, keeps 6 solid blocks under every
  water's floor, floods the caves under the sea and walls off the dry caves beside it. Undercuts (alcoves, sea caves)
  are left; a sea cave's floor under the sea's level takes the sea's water.
- 2: beside a stream, lattice ground standing over the map's is cut down to it (not near natural bridges), a bank the
  map has under 2 blocks over the water is a block over it, and the ground over a stream's water is cleared in its
  unbroken run (it left floating bed slabs). Falls keep their steps (checked at the cascade). Trees, rocks and land
  plants are kept off streams' and ponds' water (trees a block back, mangroves 3, fallen logs 6), vanilla's own
  surface decoration too; water plants unchanged.
- 3: a stream piece within 1.5 blocks of the sea's level over the sea floor is the sea (it had kept its bed and stood
  a block over the sea).
- Not fixed: the map's own banks 2+ over the water (gorges, valley sides; 1655 and 1294 columns) are intended and
  left. The residue in the table is unexamined except as noted. The ore veins in a chunk where caves were sealed move
  (vanilla discards ore exposed to air), e.g. 536 to 592 ores in the cascade's chunk. Vanilla worlds unchanged
  (24 of 24 chunks). Decorated coastal chunks about 2% slower (116 to 118 ms).


## Mouth fixes after playtest 5 (banks out in the sea, blocked mouths)

Same probe, 1261 chunks on seed 20261112 and 1275 on seed 777, before (9af7bb7) and after. Two checks are new: land
strips (a dry block at y 62 with water on both sides across it, sea on one, within 3 of a stream's line) and blocked
mouths (a stream's water near the sea flooded through the generated blocks, not the map, to the open sea).

| Check | 20261112 before | after | 777 before | after |
|---|---|---|---|---|
| Land strips in the sea on a stream's line (columns / chunks) | 1512 / 86 | 199 / 53 | 1692 / 85 | 198 / 43 |
| Blocked mouths | 82 of 82 | 0 of 68 | 110 of 110 | 4 of 93 |
| Loose stream water | 821 | 130 | 539 | 112 |
| Water's surface over dry ground beside it (columns) | 433 | 62 | 307 | 65 |
| Loose sea water | 139 | 198 | 186 | 206 |
| Thin sea floor (sea columns) | 109 | 190 | 154 | 190 |
| Stream bed strip out at sea | 65 | 49 | 9 | 28 |

- Cause of the strips: a mouth's pieces run on past the coast, and bars (ground at the piece's level, sand or
  gravel) along their edges and the lip clamp built one-block banks for them over the sea (e.g. 2332,5712 on seed
  20261112). A piece within 1.5 blocks of the sea's level where the ground or the land without streams is under the
  sea's level is now the sea: no bar, island, lip or bank fill, no stream water or bed, its floor at least 2 under
  the sea. Its `channel` mark stays (streamside plants and the probe still find the line).
- Cause of the blocked mouths: ground a few tenths under the sea's level made a dry flat flush with the sea's
  surface across the mouth, and one-block diagonal streams met the sea only at a corner. Both are fixed (the floor
  above; a dry inner corner between two waters at the same level is water). The old check missed it because it
  asked the map, where the mouth was open.
- Not fixed: the 199 / 198 strip columns left are the coast's own flats at 62.x beside a mouth (checked at
  -4593,3237 and -3724,-4878), not banks out at sea; 4 blocked mouths on seed 777 unexamined. Loose sea water, thin
  sea floor and the bed strip rose a little and are unexamined. Vanilla worlds unchanged (24 of 24 chunks).

## Tree species after playtest 5 (trees.md, "Species")

There are 18 real-world species, built natively from vanilla blocks as rare landmarks in 20 biomes:
- baobab and umbrella thorn;
- kapok and banyan;
- bald cypress, weeping willow and red mangrove;
- English oak and Lombardy poplar;
- beech and paper birch;
- yew;
- sequoia and Scots pine;
- Monterey cypress and bristlecone;
- Joshua tree;
- weeping cherry.

All figures below are on seed 20261112, before (907e3a0) and after.

| Measure | Before | After |
|---|---|---|
| Canopy share, 15 biome squares | 9.7% | 9.9% |
| Mix one / two / three+, biome squares | 44 / 40 / 17 | 42 / 38 / 19 |
| Canopy share, 16-square grid | 5.3% | 5.3% |
| Cost, ms a decorated chunk (5 squares, 3 alternating runs) | 65.4 | 64.9 |
| Species per km² of their biome | | 2.7–17.9 |
| Species dumps that grew a tree | | 67 of 71 |

- **Vanilla worlds are unchanged** (24 of 24 chunks).
- **Weak:** footing failures make Lombardy poplar and bald cypress rare in practice. The sheet has no old mangrove.
  Far shapes are generic.
- **Not seen in game.**

## Species rework (trees.md, "Species rework")

Six species were rebuilt so they read as themselves: weeping willow, red mangrove, bald cypress, Joshua tree,
Monterey cypress and bristlecone (`docs/trees/rework.png`). Each species' chunk now decides once, and its builder
tries 16 spots in the chunk.

| Measure | Before (97641d4) | After |
|---|---|---|
| Species' chosen spots that grew (20 a species, 16000 blocks) | 251 of 310 (81%) | 290 of 312 (93%) |
| Weakest | sequoia 7 / 20, yew 10 / 20, kapok 12 / 20 | Monterey cypress 16 / 20, yew 17 / 20 |
| Cost, ms a decorated chunk (5 squares, alternating runs, the first cold run left out) | 89.7 | 90.9 |

Vanilla worlds are unchanged (24 of 24 chunks), and the preview tests pass. Not seen in game.

Second fix (trees.md, "Second fix"): the Joshua tree is now an upright candelabra (a straight trunk of 4,
arms that rise as much as they reach, 4 to 6 separate tufts). Its old arms ran out 2 for every 1 up, so it
sprawled. The bristlecone is now squat and tidy: one clean dead half, two tufts, two spikes, all one piece.
Its "detached" dark cluster was a cliff edge in the ground under the sheet's tree. Grown / chosen is
unchanged (20 / 20 and 19 / 20), and cost is 59.3 to 59.3 ms a chunk. Not seen in game.

Third pass on the Joshua tree (trees.md, "Third pass"): 9 high every time on a bare trunk of 4. Bare log arms
fork out and up, with a small plus tuft at each tip only. A tree is not built where a dune would cut an arm.
Grown / chosen is 20 / 20, all one piece, and cost is 58.3 to 58.0 ms a chunk. Not seen in game.

After James's in-game notes (trees.md, "James's notes after playing"): the species are several times as
common, in patches (groves, rows, clumps and scatters) built around each cell's chosen chunk (10 to 100 trees a
km² of their biome, from 3 to 20). The giants stay the rarest. Jungle and dark forest are now dense and nearly
continuous: canopy 46% and 69% (was 15% and 33%), matching vanilla's trees on the same terrain. Poplar rows have
air between columns, the Monterey cypress table is solid, and the bristlecone's dead wood is stripped birch.
Grown / chosen is 283 / 317 chunks (347 trees). Cost is about 2 ms a chunk more. `docs/trees/patches.png` draws
six patches. Not seen in game.

Fixes after the patches (trees.md, "Fixes after the patches"): the Monterey cypress crown is a flat, sheared table
of thin layers (2 or 3 high, 10 to 12 across). It now grows only on the coast (within about 100 blocks of the sea,
below y 120), and 20 / 20 grow (was 12 / 20). No species stands on snowfield ground, so weeping cherry grows 7 / 7
(was 8 / 18). Banyan in its jungle groves is 25.9 trees a km². Not seen in game.
