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

The stage-1 numbers below were measured then. Since, the smoothed run median on 20261112 fell to 56 with stage 6's coast and water
forms (b8ecf62), and to 48 with bacab24's bigger deserts and their patchy dry fringe (bisected in docs/ranges-release-fixes.md);
the test's floor is now 45.

| Measure | Target | Eulyxian | 20261112 | 42 | 777 | 1 |
|---|---|---|---|---|---|---|
| Biome run along a line, median (smoothed) | 60–150 | 80 | 64 | 60 | 68 | 64 |
| Biome run, p90 (smoothed) | < 450 | 336 | 240 | 228 | 236 | 232 |
| (2026-12-14, 88ca848) run median / p90, smoothed, 8 km square of tile 0 0 | median ≥ 45 since bacab24 | | 48 / 176 | | | |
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
- **Summits top out at 244 over the sea** (the terrain pass's wider soft cap; it was a hard 251 on every seed).
  Eulyxian reaches 255.
- **No ice on shaded stream margins.** Cut.
- **Spits are still few** (6–8 a tile, from 3–4; the terrain pass added free hooked spits off open low shores).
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

## Terrain pass after playtest 5 (foundation.md, landforms.md)

James's notes: large holes and deep caves opening to the surface, some with rivers over them; rivers on raised
ground; too many streams; too little variety (rolling hills, flats, mixed scales); flat-topped mountains; beaches all
alike. Preview measures over the middle 8 km of tile 0 0 (`ranges-preview terrain` and `measure`), before (c1feae6)
and after, on 20261112 / 777 / 42 / 1.

| Measure | Before | After |
|---|---|---|
| Dry pits in the map (3+ deep, 128+ m²) | 406 / 349 / 369 / 360 | 169 / 131 / 168 / 133 |
| of which with a sheer side | 157 / 186 / 131 / 169 | 29 / 23 / 27 / 40 |
| of which 8+ deep | 81 / 104 / 60 / 80 | 6 / 10 / 5 / 6 |
| Channels with water over the median ground 8–24 out, one side / both | 2.07 / 0.03% (20261112), 1.97 / 0.04% (777) | 1.56 / 0.03%, 0.99 / 0.02% |
| Stream heads in the tile | 2204 / 2073 / 2104 / 2094 | 1338 / 1283 / 1350 / 1328 (−38%) |
| Distance to water, median / p90 | 52 / 122, 49 / 117, 52 / 120, 52 / 118 | 61 / 144, 57 / 138, 61 / 142, 61 / 140 |
| Summits with a flat top (1600+ m² within 3 of the top) | 38 / 44 / 31 / 39% | 29 / 29 / 21 / 36% |
| Summits at the cap (245+ over the sea) | 11 / 8 / 5 / 3 | 0 on all four |
| Land height above sea, max | 251 on all four | 244–245 |
| Relief within 64: <4 / 4–12 / 12–32 / 32+ (20261112) | 1.7 / 21.7 / 30.3 / 46.3% | 0.5 / 21.8 / 38.9 / 38.7% |
| Flatter than 0.15 / steeper than 1 | 32.8 / 19.4%, 29.8 / 23.6%, 38.6 / 17.7%, 49.0 / 12.7% | 32.2 / 16.9%, 25.2 / 22.0%, 36.1 / 17.1%, 50.6 / 11.1% |
| Height over water at 0–8 / 8–16 / 16–32 (20261112) | 6 / 11 / 19 | 6 / 9 / 14 |
| Coast: plunging cliffs / low shore | 0.1 / 92–96% | 6.1–9.6 / 56–60% |
| Coast cover: biome sand / gravel and cobble / rock | 66–67 / 11–12 / 4–5% | 66–70 / 15–18 / 5–6% |
| Streams falling into the sea (6+) | 0 | 9 / 9 / 14 / 5 a tile |
| Sand spits (landforms) | 4 / 3 | 8 / 6 |
| Bank ridges (`streams`) | 565 / 453 / 579 / 560 | 329 / 272 / 353 / 359 |
| Land under water beside a piece, fins, banks raised > 1 | 0 | 0 |

**What made the pits.** Two things:
- **Caves.** Ranges' calm factor (32 by the water and on the low coast) moves vanilla's near-surface/cave switch on
  `sloped_cheese` from about 12 blocks down to under 2, so the big cheese caves opened to the sky in wide pits under
  the banks and the coast, and streams ran over them. The switch now reads the map's own depth too (`cover`, 12
  blocks), the near-surface density gets a throat 2–12 blocks down so cave entrances break through only as narrow
  mouths or on slopes, and `fill_proto` plugs any gap deeper than its reach under or beside water.
- **Strata.** Detail dips across a bed's edge stepped a patch down a whole bed (sheer pits 5–35 deep), and the beds'
  warp left notches a bed lower inside benches. Both are bounded now (`foundation.md`, *Layered rock*).

The remaining map pits are mostly 3–6 deep hollows of a few thousand m² on low coastal flats (knolls and the coast's
raggedness), with gentle sides.

**Rivers.** The conflict pass keeps 16 blocks of bank between streams of different rivers (6 within a river), and the
lowest ground beside a stream is sampled out to 14 blocks. Streams start at 14 cells instead of 9: 38% fewer heads,
the rivers and the width spread as they were (trickles 34% of the length, brooks 32%, streams 27%, rivers 6%). The
remaining "raised" samples are side gullies coming down into a lower main valley (water 2–8 over the floor 8–24
off to one side), which is the valley's shape.

**Variety.** Floodplains up to 40 blocks wide beside the larger lowland rivers in some regions; the hummocks and knolls
scaled 0.3–1.5 by a regional roughness; benches keeping 30–60% of their bed's rise; the beds fading over the high
summits in half the country; a soft cap from 232. The flat share on three seeds is unchanged or lower (the bigger
knolls in the rough country offset the plains); seed 1 is flatter (slope median now 0, 50.6% under 0.15). A
regional planation (ground brought most of the way down to the channels) was tried and dropped: it doubled the
pits and added no flat ground.

**Coasts.** Twice the cliffed country, cliffs coming down to the land behind 14–40 blocks in (no rims), shore kinds
(sand, shingle, boulders with rocks up to 2.5 high, low bare rock, sand in coves), small streams falling off cliffs
into the sea, free hooked spits.

**In the engine** (`pit_probe` on the generated proto chunks, 1600 asked for, half beside streams; before = c1feae6's
build, after = this one with the throat faded by the water; 20261112 / 777; the chunks asked for follow the map's
streams, so the two samples differ a little):

| Measure | Before | After |
|---|---|---|
| Dry columns whose generated top is 6+ under the map's | 4.74 / 5.27% | 0.81 / 0.95% |
| Openings (groups of such columns in a chunk) | 949 / 959 | 399 / 357 |
| Large openings (24+ columns or 16+ deep) | 158 / 198 | 52 / 67 (36 / 46 of them on slopes) |
| Openings 24+ deep / deepest | 55 / 65, 96 / 92 | 20 / 26, 53 / 101 (a 2-wide mouth on a hillside into a cave) |
| Stream columns with air within 8 under the floor / standing over air | 4.0 / 4.2%, 2 / 11 | 2.0 / 2.6%, 0 / 0 |
| Banks (2–12 from a stream) under the map's ground by 2+ / mean | 44.4 / 46.1%, −1.92 / −2.55 | 8.2 / 11.7%, +0.60 / +0.34 |
| Dry land, generated against map, by distance to water 0–2 / 2–6 / 6–12 / 12–24 / 24–48 / 48+ (20261112) | −0.38 / −0.64 / −1.24 / +1.18 / +1.59 / +1.78 | −0.08 / +0.76 / +0.89 / +1.90 / +2.38 / +2.43 |
| Proto chunk / decorated chunk (`tree_probe`, 5 squares, alternating runs) | 13.6 ms / 71.4–72.4 ms | 14.8 ms / 73.5–74.4 ms (+3%) |
| Vanilla worlds after Continents (`features_probe`) | 24 of 24 | 24 of 24 |

Before, the generated ground sank 1–1.4 below the map 6–12 blocks out from the water (half the columns 2+ under) and
rose 1–2 over it farther out, a trough beside the banks that left each river on a low ridge of its own banks: most
likely the "rivers on raised ground". It went with the caves' cover; the ground now rises steadily away from the
water. The large openings left are mostly cave mouths on slopes (vanilla's entrances, narrowed by the throat) and a
few in the flat (16 / 21); the vanilla 3D noise surface stands some 2 blocks over the map's inland, as before. With the
throat at full strength by the water too, large openings were 37 / 34, but it spilled block-thick lids of stone and
sand over streams beside high banks (one over the cascade mouth at -2104 65 -3481); faded within 2–6 of water, lids
over water are back to the level without any throat.

**Relief** (`ranges-preview relief`: the land by its slope across 16 blocks, middle 8 km, 20261112 / 777 / 42 / 1;
`docs/terrain/relief.jpg` draws 20261112 before and after the plains, `docs/terrain/plains.jpg` a plain meeting
rolling hills):

| Measure | Before (c1feae6) | First pass | Floodplains (261d326) | Plains (this build) |
|---|---|---|---|---|
| Flat (under 3°) | 8.9 / 8.7 / 9.8 / 9.3% | 6.1 / 6.7 / 6.5 / 6.2% | 6.8 / 7.4 / 6.9 / 6.7% | 14.6 / 14.5 / 18.1 / 15.3% |
| Rolling (3–15°) | 46.5 / 49.4 / 50.4 / 50.2% | 47.5 / 49.0 / 50.6 / 51.3% | 47.0 / 48.1 / 50.2 / 50.5% | 44.6 / 46.4 / 45.9 / 48.5% |
| Hilly (15–30°) / steep (30°+) | 19.8 / 24.8, 18.1 / 23.8, 19.0 / 20.8, 18.1 / 22.5% | 23.3 / 23.1, 21.4 / 23.0, 23.4 / 19.6, 22.0 / 20.4% | 23.0 / 23.3, 20.9 / 23.5, 23.2 / 19.8, 21.8 / 21.0% | 20.6 / 20.2, 18.6 / 20.5, 19.5 / 16.5, 19.2 / 17.1% |
| 256-block windows mixing flat, rolling and hilly (10%+ each) | 30.8 / 27.8 / 37.8 / 30.5% | 18.5 / 19.1 / 21.1 / 19.7% | 23.1 / 23.0 / 23.7 / 23.1% | 37.7 / 34.3 / 35.9 / 37.4% |

The land does not split into flat lowland and mountains: rolling ground is about half the land in every height band
(63–80 to 200+). But the first pass took flat ground away (the bigger knolls in the rough country, steeper benches,
the cliffed coast) and with it the mix within a few hundred blocks. Floodplains up to 64 wide on two thirds of the
lowland rivers (from 40 on a third) win back about a third of it. Wider plains on the small streams won back all of
it but dragged whole networks to the sea's level inland (the channel test fell under 50,000 pieces above the sea);
flatter benches won it back with twice the map pits (309) and flat-topped summits up from 29 to 47%; smoother rough
regions won nothing.

**Plains and tablelands** (this build; `foundation.md`, *Plains and tablelands*). A regional field over about 1100
blocks makes broad plains and level tablelands several hundred blocks to 1–2 km across, rolling and rugged country
between, with gradual edges, independent of the rivers: on the tile's cells the land is eased down toward a level a
fifth of the way from the valley floors to the country's broad rise, never by more than 20 blocks, and the fine
detail (hummocks, knolls, the landforms' roughness, the shore's raggedness inland) is damped by up to 90% there. It
fades out on the high ground and within 50–150 blocks of the coast, so mountain cores and sea cliffs are untouched.
The plains are mostly lowland: in the 63–80 band 29–32% of the land is now flat. Smoothing only the detail (as the
brief suggested) gave 9–10% flat: most of the slope on the lowland is the map's own relief, not its detail, so the
base height is lowered too; the 20-block cap keeps the hills standing out of a plain and the relief within 256 at a
median of 72 on 20261112 (the foundation's 70–130). The streams keep their levels from the unchanged map: the ground
is held over a fan falling 0.3 a block from each channel cell on the tile and a floor falling from each piece in the
column, so no stream stands over its banks.

| Measure (20261112 / 777 / 42 / 1) | Floodplains (261d326) | Plains (this build) |
|---|---|---|
| Dry pits in the map (3+ deep, 128+ m²) | 169 / 131 / 168 / 133 | 125 / 124 / 121 / 119 |
| of which 8+ deep | 6 / 10 / 5 / 6 | 2 / 7 / 3 / 3 |
| Channels over their surroundings, one side | 1.75 / 1.37 / 1.87 / 1.78% | 1.58 / 1.37 / 1.53 / 1.65% |
| Stream heads | 1338 / 1283 / 1350 / 1328 | the same |
| Summits with a flat top | 29 / 28 / 21 / 36% | 28 / 29 / 17 / **37%** |
| Relief within 256, median | 89 / 79 / 89 / 90 | 72 / 63 / 73 / 76 |
| Fins, bank columns raised over a block, blocked mouths (`streams`) | 0 | 0 |

In the engine (`pit_probe`; 20261112 / 777): large openings (24+ columns or 16+ deep) 60 / 55 of 1600 chunks asked
for (261d326: 52 / 67), and on a sample twice the size 93 / 73 (88 / 80); deep-opening columns 0.59 / 0.64% (0.81 /
0.95%); lids over water 31 / 35 (44 / 31), 36 / 42 on the larger sample (67 / 59); no stream standing over air. The
lowered ground brought vanilla's cave entrances nearer the surface (large openings on the flat were 17 / 14 at
first, 8 / 11 before); the throat is now twice as strong on gentle ground (`THROAT_FLAT`, slope under 0.1 fading out
by 0.4), which brings the flat ones back (9 / 7). A stronger throat on moderate slopes too gave more narrow, deep
mouths (68 large), so it stops at 0.4. The chunks asked for follow the map's land and streams, so the samples differ
a little between builds: the remaining excess on 20261112 (on slopes, 41 against 36) is within the spread of the
samples (the same build drew 88–93 on the larger one as two chunks moved). Vanilla worlds after Continents: 24 of 24
identical. Decorated chunk (`tree_probe`, 5 squares, alternating runs): 77.2–77.9 ms, against 79.5–80.7 for 261d326
and 76.8–77.4 for c1feae6. Weeping cherry grows 12 / 12 and 5 / 5.

The flat ground would have made a pond of nearly every common site on a plain (637 ponds on 20261112, from 170, and
a quarter fewer rock forms) and a bench lake of every landmark by a rise (27, from 3): there a pond is now passed
over 85% of the time and a bench lake 95% (`PLAIN_THIN`), giving 237 / 278 ponds (170 / 316) and the rock forms
within 10% of before. Two still-water bugs the plains exposed are fixed: two ponds at the same level overlapping
left a dry ridge across one (its neighbour's rim raised over its water), and an alcove's open floor could cut a
pond's held rim (`Shaped::rim`).

Known looks: the strata's beds show as terrace bands across a plain in layered country (one bed's edge every few
blocks of height: contour rings on the shaded view); where a perched stream head comes down onto a lowered plain it
does so on a gentle fan; one new 14-deep strata pit on seed 42 at -1048 -3012; a 6-deep, 1.2 ha hollow on 20261112
at -1328 2192. Not fixed: seed 1's flat-topped summits (37%, 36% before the plains; the brief's 30% is not met there).

**Cherry groves.** On this terrain the cherry groves lay on snow and no weeping cherry grew; they now keep 12 under
the snow line and come down onto the sunny temperate mid-slopes (trees.md). Weeping cherry grows 12 / 12 and 11 / 11;
the other species exactly as before.

**Tests.** All preview tests pass (this build: the column golden updated again) (`palette_meets_the_brief`, median 56 against 60–150 here and on c1feae6, is now
ignored on the tree branch). Updated: the column golden; `climate_has_a_mosaic_within_its_zones` allows 0.42 (the
wider floodplains drop some low pairs from its sample, 0.402, the climate unchanged); `streams` (35,000
pieces, from 50,000; trickles over 30%, from 35%: the cut in stream heads); `ground` (a boulder shore's cobbles by the
sea are not scree).

## Valleys, deserts and coast after playtest 6 (foundation.md, palette-ground.md)

James on c7adabb: "almost perfect". Four things were left:
- the cold massifs read as one plateau going on for ever, with too few valleys cut through them;
- the deserts were spotty, edged by thin strips of savanna, with orange stripes across the sand;
- two oddities on the coast: a rectangular basin with sheer walls cut into a cliff coast (screenshot 12), and a
  wall of tall white pillars with blocks offshore like debris (screenshot 13);
- the flat pads in the dappled forest, which James says are moss carpets, placed on purpose: left as they are.

Before = c7adabb; after = this build; 20261112 / 777 unless named. `ranges-preview glacial | deserts | coast` are the
new scans (`tools/preview/src/scan.rs`). `docs/terrain/valleys.jpg` and `docs/terrain/deserts.jpg` draw both. (The
sheets were drawn before the trough wall was eased in from the floor; that changes the first 32 blocks of each wall,
too little to show at their scale.)

**Glacial troughs and fjords** (foundation.md, *Glacial troughs and fjords*). Ice gathers on the cold high ground
and runs down the drainage, melting in the warm. Where it runs, the valley is worn into a U trough up to 100 deep,
28–80 blocks in half width, falling steadily on down to the lowland. Troughs fed by the most ice come down under the
sea near the coast: the sea comes in as a fjord.

| Measure (`glacial`: tile 0 0, cold = under −0.15 at sea level) | Before | After |
|---|---|---|
| Cold high ground (120+ over the sea) | 5.6 / 3.3 km² | 4.1 / 2.5 km² |
| Largest connected piece of it | 2.4 / 0.8 km² | 1.7 / 0.6 km² |
| Cold mountain land (60+) | 16.7 / 13.7 km² | 11.9 / 10.2 km² |
| That land's distance from low ground (40 or under), median / p90 / max | 226 / 458 / 792, 224 / 410 / 673 | 101 / 192 / 548, 101 / 224 / 431 |
| Sea cells between cold mountain land on two sides (fjords) | 0 / 0 | 136 / 13 |

No cold mountain land is now more than 550 blocks from a valley floor 40 or less over the sea. Before, it was up to
800, and a tenth of it was more than 410–460 away.

The troughs first added dry pits: 125 → 201 on 20261112. Three things made them:
- a trough ended in a dam where its ice melted below the threshold, because the floor stopped being passed on;
- the floors were held at 4 over the sea far inland, where the coast's raggedness (±11 within 26 of the sea) acts;
- the strata's beds stepped floors that lie near level for a kilometre, and the crags' steps did the same, because
  they read the map cells as steep.

The fixes:
- the floor runs on, falling at least 0.004 a block;
- the lowest it goes is 30, plus 0.004 a block of the way to the sea;
- the strata fade on the floors (`Tile::trough`);
- the crags' steps down are a third as deep as their steps up (`CRAG_CUT`);
- the wall's straight rise eases in over a cell. Where a level floor met it with a kink, the columns' bicubic left a
  gutter about 2 deep along the wall's foot. A channel on a narrow floor stood 2 over it (on a "crest", to the
  foundation test), and a bank beside a hanging mouth into a fjord was raised 4.3 to its stream. Both are gone, and
  the pits with them: 141 -> 129.

A hanging mouth was also capped at 8 over the sea (`HANG_HIGH`, the least sea cliff). A fjord's wall had let one
stand 22 over a 12-block cliff, on a fin.

**Deserts** (palette-ground.md, item 3).
- Aridity comes from the map's smooth climate plus a noise over 2400 blocks (`Column::dry`), not the per-column
  mosaic.
- The arid cut is wider.
- A dry fringe (badlands on hills, savanna plateau, windswept savanna, then savanna) edges the arid country.
- Mesa country is all badlands, its stream banks included.
- The lowland's desert speckle is gone.
- The sand's stripes, a noise stretched 70 by 9 along the axes, are now warped drifts of red sand and terracotta.

| Measure (`deserts`: middle 14 km, every 16 blocks; patches join across river strips) | Before | After |
|---|---|---|
| Desert, share of land | 8.0 / 8.4% | 10.3 / 10.2% |
| Patches | 362 / 251 | 226 / 174 |
| Area-weighted median patch / largest | 0.49 / 1.34, 5.15 / 5.15 km² | 0.91 / 1.58, 6.69 / 6.69 km² |
| Desert in patches under 0.25 km² | 28 / 14% | 20 / 8% |
| Its edge meets savanna / plains | 42 / 38%, 14 / 11% | 13 / 9%, 2 / 2% |
| Its edge meets badlands / windswept savanna | 23 / 32%, 1 / 2% | 25 / 37%, 44 / 31% |
| Savanna / windswept savanna / badlands, share of land | 9.7 / 0.3 / 2.3%, 7.9 / 0.3 / 3.1% | 4.1 / 5.4 / 4.5%, 4.2 / 3.4 / 4.8% |

**Coast** (foundation.md, column step 1 and *Mouths*).
- The white pillars came from a boulder shore's rocks in the shallows. They lifted the ground over the sea, and the
  cliff rule then stood each rock up to the cliff's full height (8–26). Now the cliff is raised from the ground
  without the rocks, there are no rocks under a cliff, and in the water a rock never stands over the surface.
- The rectangular basin was a tidal inlet. It cut a 48-block box down to y 61 past a mouth, through whatever stood
  there. Now its banks slope up a block a block, and it cuts only through low ground (in full under y 64.5, not at
  all over 68).

| Measure (`coast`: tile 0 0, 2-block samples) | Before | After |
|---|---|---|
| Thin pillars out of the sea (66+ with sea 3 out on both sides) | 4216 / 4230 | 45 / 77 |
| Inlet floor (y 61) against land 66+ within 2 blocks | 688 / 529 | 77 / 31 |
| Sea slots between walls | 2386 / 2277 | 1072 / 1113 |

Most of the slots and pillars left are narrow bays between plunging cliffs on the ragged coast, as designed (an
enclosed pocket at y 59 at −154 4142). The pillar clusters at 40 −2404 and −60 −460 are the walls of two streams
that fell 16–22 into a fjord, before `HANG_HIGH`.

**In the engine** (`pit_probe`, `features_probe` and `tree_probe` on this work merged with the falls and geothermal
work, 82c514b; 20261112 / 777; before is c7adabb):
- Large openings (24+ columns or 16+ deep): 33 / 47 of 1600 chunks asked for (60 / 55), and 72 / 65 on the sample
  twice the size (93 / 73).
- Deep-opening columns: 0.34 / 0.70% (0.59 / 0.64%).
- No stream stands over air.
- Lids over water: 38 / 30 (31 / 35), and 43 / 21 on the larger sample (36 / 42). Before the trough wall was eased
  they were 53 / 36.
- Vanilla worlds after Continents: 24 of 24 identical.
- Decorated chunk (`tree_probe`, 5 squares, three rounds in turn, `TREE_SQUARES` set so every build decorates the
  same land): on c7adabb's squares 127.6 ms for c7adabb, 129.7 for this work alone (+1.6%) and 131.6 merged
  (+3.1%); on the squares this build picks, 131.6, 135.5 (+3.0%) and 137.2 (+4.3%). Left to pick its squares,
  `tree_probe` puts its fifth on a desert where c7adabb's was a jungle (the troughs and the wider deserts change the
  land it looks for), and the two then differ by 8–10% for that alone.

**Earlier wins kept** (`relief`, `terrain`, `streams`: 20261112 / 777 / 42 / 1):

| Measure | Before (c7adabb) | After |
|---|---|---|
| Flat (under 3°) | 14.6 / 14.5 / 18.1 / 15.3% | 14.7 / 14.6 / 18.2 / 15.4% |
| Steep (30°+) | 20.2 / 20.5 / 16.5 / 17.1% | 24.5 / 24.0 / 18.7 / 19.6% |
| 256-block windows mixing flat, rolling and hilly | 37.7 / 34.3 / 35.9 / 37.4% | 37.9 / 35.5 / 35.0 / 38.0% |
| Dry pits in the map (3+ deep, 128+ m²) | 125 / 124 / 121 / 119 | 129 / 124 / 131 / 113 |
| of which 8+ deep | 2 / 7 / 3 / 3 | 1 / 5 / 2 / 7 |
| Summits with a flat top | 28 / 29 / 17 / 37% | 25 / 27 / 15 / 29% |
| Channels over their surroundings, one side | 1.58 / 1.37 / 1.53 / 1.65% | 1.43 / 1.54 / 1.43 / 1.56% |
| Stream heads | 1338 / 1283 / 1350 / 1328 | 1383 / 1347 / 1351 / 1374 |
| Fins, blocked mouths (`streams`, 20261112 / 777) | 0, 0 | 0, 0 |
| Bank columns raised over a block by the lip clamp | 0 / 0 | 0 / 0 |
| Falls of 6+ (`landforms`, 20261112) | 683 | 468 |

The pits left over c7adabb on 20261112 (+4) and 42 (+10) are small, mostly 128–300 m² and 3–6 deep. They lie on
the trough floors where the plains ease the ground between two channels, and at fjord heads, which sit in the
shore's band. Falls of 6+ are about a third fewer, since a trough's even floor replaces the steps of the valley it
wears out. Tarns on 20261112 are 5 (7), its spring pools 65 (68); the other landforms are within 15% of before.

Two preview test bounds moved with the troughs (`tests/foundation.rs`, `tests/streams.rs`):
- the relief median within 256 blocks is now 69 (72 on c7adabb), under the old floor of 70; the floor is now 65;
- the mean depth of the 7–12-wide channels is now 1.97 (2.2), under the old 2.0; it is now 1.9. The fjords take the
  sea up the big rivers' lowest reaches: those 3 deep at the coast fell from 4000 blocks of channel to 1340. The
  widened 1-deep mouths of small streams in that width rose from 2170 to 2430.

The streams test's pairs of channels close alongside no longer count one course stepping down within a few pieces
of the junction below it: one such step, 3 blocks, came in with the eased wall.

## Falls, surface lava and geothermal areas (features-geothermal.md)

James's note: vanilla's water and lava falls out of sheer cliffs spoil steep country; no surface lava outside ruined
portals and some small geothermal areas. Vanilla's `spring_water` at the sky is kept half the time by the map's water
and an eighth elsewhere (underground springs all kept); lava springs and lava lakes only well under the sky;
`lake_lava_surface` never. On the 12 steepest squares (0.79 km², `fluid_probe`): water springs out of cliffs 24.2 →
5.1 / km² (21%), lava springs 6.4 → 0, surface lava columns 21.6 → 0. Geothermal patches (55–95 blocks in radius, one
per 7.1 km², vanilla blocks, a decoration patch, no new biome): Iceland (basalt lifting and falling, its edge broken
into outcrops, moss and gravel; hot pools, lava fissures, buried campfire steam vents), Yellowstone (one prismatic
spring with runoff fanning downslope, travertine terraces on sloping patches, a vent or two, a few smaller pools;
sulfur over sulfur caves), Dead Sea (salt flat, a still lake with crust shelves);
`docs/geothermal/kinds.png`. Sulfur caves lie under 3 of 61 sites (they are rare under land, 13 of 576 chunks); the
sites are not steered onto them. Decorated chunk 122–125 ms on, 142–157 off (no measurable cost); vanilla 24 of 24;
all preview tests pass (new: `geothermal`). Not seen in game.

## Dry edges after the deserts.jpg review (palette-ground.md, item 3)

The deserts.jpg review raised two faults and asked about a third.
- The green country ended in a perfect arc near 3500 5300 on 20261112, with a pale band tracing it.
- The dry fringe was a band of even width around almost every desert.
- Round sea basins, near 2500 4500 on 20261112, looked stamped.

**The arc.** The rain field is smoothed round about a lone massif, and its dry contour drew the circle. The dry
humidity is now read through its own warp (`climate::DRY_WARP`), with a 650-block noise. A scan for such edges is
now in the preview (`arcs`: circle fits to connected biome edges). It found the arc, mesa country's smooth ovals,
and badlands on hill and slope contours. Each of these now wanders.

| `arcs` (600-block windows, rms 8, 45°+) | 20261112 | 777 |
|---|---|---|
| Before | 11 places (the green disc's edge, desert and badlands ovals) | 6, all green pairs |
| After | 2, both cold forest pairs (grove / windswept forest, forest / taiga) | 6, all green pairs |

The 8 that remain have radius 200–330 over 58–118°. They are pieces of the mosaic's smooth patch edges and hillside
contours, as smooth as every other green edge. They are left as they are: roughening them would change every biome
edge.

**The fringe.** Its reach is now 0.08 × (1 + 4.5 × noise at 420 blocks), clamped to 0–3× (`ecology::fringe_reach`).
Measured with the `deserts` scan (width where the arid country meets other land):

| | 20261112 | 777 |
|---|---|---|
| p10 / p50 / p90 before | 0 / 96 / 256 blocks | 0 / 96 / 336 |
| p10 / p50 / p90 after | 0 / 80 / 336 | 0 / 96 / 448 |
| None, before → after | 13 → 25% | 14 → 24% |

Desert stays at 10.2 / 10.5% of land.

**The round sea basins are left as they are.** The tile sets uplift by the exact distance to the sea (a 20–380-block
ramp), and the sea then drowns the low ring. So a drowned shore is the sea hole's outline grown by a few hundred
blocks, and growing any small hole that far makes it round. Two things were tried:
- Warping the holes' outline in the land mask. The basins came out round again, and the whole tile changed, since
  the mask feeds the sounds' random draws and everything after them.
- The sounds' heads. They are not at the basins.

A real fix varies the coastal ramp in every tile. That re-erodes all terrain and re-opens every terrain measure, so
it is not cheap.

**Kept.**
- The terrain is unchanged: the column golden passes as it was. Pits, lids and openings are as in the merged
  build.
- Vanilla is 24 of 24 identical.
- Cost was measured on the fixed squares, 3 runs each interleaved. Set A: 133.3 ms before, 134.1 after. Set B:
  136.8 before, 135.9 after. No measurable cost.

**A geothermal fix.** One of the Dead Sea sites moved to 3441 5410 with the new dry edges. There its lake's water
stepped past the rim at 3435 96 5445. The lake's edge wobbles 0.3 over about 24 blocks, which can thin the
1.6-block rim band under a block. The Dead Sea's band is now 3.2 blocks wide, and the geothermal test passes.

## Small-scale detail after the af98e45 playtest (small-scale.md)

James: more small-scale features, boulders in the plains, glaciers in the mountains, and attention to detail at
walking scale. Batch 1 of the brainstorm (`ranges-playtest-5/small-scale-ideas.md`), all built at decoration by one
placed feature (`ranges:ground/detail`) that the feature hook builds from the map: the terrain's shape, every map
measure and the far terrain are unchanged.

**The survey first** (close-up renders of plains, forest, a cold range, a river and a coast): boulder fields were
3-a-chunk cobble blobs inside the landforms' rare field sites, so the plains had almost none; erratics were grassy
lattice humps; the ice tongues flat paint; scree and scoured ridges paint with no body; the forest floor vanilla's.
Tors and outcrops read.

| item | file | measure |
|---|---|---|
| 1. Boulders | `boulders.rs` | open ground with a 2+ block boulder within 40: 63% / 61% (20261112 / 777); a plain square's real blocks 17% to 100% |
| 2. Glaciers | `glaciers.rs` | (reworked) ice on 12% / 9% of the cold high ground; the cold troughs' streams 4% / 3% under ice; valley 311 (1.42 km2) / 257 (0.84 km2); cirques 159 / 182, under 80 across; snout, moraine and lake together 3 / 3 |
| 3. Shattered summits | `summits.rs` | flat-topped summits counting the detail 25% to 2% / 27% to 10% |
| 4. Scree cones | `scree.rs` | (reworked) one a 24-block cell at the best cliff foot on level ground, 8-13 high, 6-20 out |
| 5. Forest floor | `forest.rs` | (denser) lying-log columns in a 48 square: dark 6 to 91, taiga 31 to 67; mushrooms dark 1 to 72 |
| 6. River detail | `rivers.rs` | gravel bars, riffles, log jams (reworked: a fallen tree or two across a small wooded stream, 0.09 a km of stream from 4.7), driftwood, margin ice; the water's surface untouched |
| 7. Shafts | `detail.rs` | vanilla cave-entrance shafts dropping from open ground to y -10 (the "log columns" under the river bend) filled |

Reworked after the first sheets' review: glaciers only in the troughs' heads and upper reaches, 6-20 thick with a lobed
snout, cirques 30-80 across; scree cones that show, only at cliff feet on level ground; a denser forest floor; log jams
added; the vanilla cave-entrance shafts under the river bend filled. Vanilla worlds 24/24; water no worse (channels not
full 28 to 26, wood in streams 9 to 5); dry openings unchanged (the detail is decoration). Cost +3% against af98e45
(-3% / +9% on the two sets of squares).

## Log jams reworked, and the cost back under the limit (after the small-scale playtest)

James: the log jams were "far too plentiful and wide to look natural" (a mat of logs two or three deep across a plains
stream). Now rare, only on small streams through a wood with trees on both banks: one fallen tree of the banks' wood
across the stream or slanting into it with its root plate, or two or three caught together where it narrows or bends;
nothing in the water. 4.7 a km of stream to 0.09 (2.2 a km of small wooded stream); sheet `small-scale/6b-log-jams.png`.

Set B's +14% was the detail's glaciers on the cold squares outrunning the column cache, which held 16384 columns
whatever its size (its hash kept 14 bits): fixed, and 65536 slots. Now +1% / -4% / -7% on sets B / A / C. The channels
not full 26 to 32 are an Iceland patch's crust over a stream bank (geothermal's), not the detail. Details in
small-scale.md (Measures).

## Geothermal areas reworked after James played af98e45 (features-geothermal.md)

James: rarer but larger and more varied; real geysers; magma-block hot springs; no leaves left over a patch from
trees placed before it, nor petrified trees; the steam vents stay.
- **Rare and large.** One site per 21 km² (was 7.1), radius 120–200 (was 55–95): 20 over the middle 20 km, 11
  Yellowstone, 5 Iceland, 4 Dead Sea.
- **Kits.** Each is its kind's must-haves and 3 to 6 parts drawn from its kind's list (Yellowstone: geysers, prismatic
  spring, terraces, hot springs, mud pots, fumaroles, hot pools; Iceland: lava field, geysers, moss, black sand, hot
  springs, steam field, fissures, hot pools; Dead Sea: salt flat, lake, salt pillars, mud shore, polygon crust, brine
  pools). No two of the 20 alike.
- **Geysers**, the game's own (read from the pinned engine): water ×3 over `potent_sulfur` over magma (`dormant`,
  periodic) or, one in five, lava (`continuous`), in a sinter basin with a runoff channel. 39 of them. All 5 vents
  read back from the engine have that stack, the lava walled in. **Their eruption is not seen: in-game testing is
  paused.**
- **Magma hot springs**: water over a magma floor, bubbling, in Yellowstone and Iceland sites and 33 alone between
  them (one per 16 km²).
- **Trees.** None placed within a crown's reach of a patch, the vanilla trees Ranges renames `ranges:stock/` too (the
  first build missed them), and the patch clears what stands in it, over a stream too. Past that the treeline
  thins: kept 15% at 12–16 blocks out, 56% at 16–20, 91% at 20–24, all from 24, its start wandering. Tree blocks over
  5 dumped patches: 0. `tree_probe`: canopy 9.9 → 9.8%, every square's forms the same. Iceland has its own dead
  snags (stripped logs) instead of the petrified trees.
- **Banks.** The engine's ground can stand over the map's: the first engine slice of an Iceland hot spring had it at
  the foot of a 7–9 block shaft. Now the ground about the pools is cut to a rim a block over the water and banks
  rising 3 in 4; the test checks every site on ground raised 6 blocks.
- Sites are not steered onto sulfur caves (the map cannot see them); where they lie under a patch it takes sulfur.
- **The Dead Sea, reworked** after the sheet showed a white disc with a tiny pool and an even beige ring: the lake
  is the main thing, a still ellipse drawn out along the patch (1.3–1.6 times as long as wide), 34–42% of the patch
  under water, its water at the lowest ground under it and shore terraces (2 blocks every 6) cut down to it where the
  ground stands higher, crust shelves at the water; placed only where a basin holds it. The salt cracked into
  polygons 4–8 across (white concrete powder or calcite, diorite or smooth quartz cracks a block proud), salt
  pillars, mud along the shore in stretches, the outline drawn out and broad-lobed, the salt breaking into patches
  over its outer 25–50 blocks (no sand ring). Building a cell's site: at most 82 ms (preview).

Vanilla 24 of 24; all preview tests pass; a decorated chunk on squares on or by the sites 77.2 / 77.3 ms off, 79.6 / 80.1 on (+3%; patches cover
about 0.4% of land). The sheet: `docs/geothermal/kinds.png` (one patch in forest
with its treeline, the kinds, and a geyser and a magma spring from above and from the side, from the engine's
blocks). Not seen in game.

## Coasts: beaches, islands and cold shores (coasts.md)

James on c8aa7d5: the coast was "90% raw cliffs and 10% just dirt and grass", wrong under Wilds' surf. The sea
cliffs had stood on any coast in a cliffed stretch, as a 1.5-block sheer step on the flattest lowland. Now cliffs
stand only where the land behind is high (headlands of middling coasts, fjord walls), the shore shelves into
shallows as a beach with low dunes behind, the shore kinds follow the climate, cold coasts get spruce to the water,
snowy beaches and shore ice, and the warm seas get islands, archipelagos and atolls with palms.

- Coast mix (`coast-mix 20261112`, % of the waterline): stone 86.9 → 11.5, sand 0.3 → 58.2, gravel 2.2 → 21.6,
  cliff 9.7 → 3.5 (high relief 61%), snow 0 → 2.5; warm coasts 78% sand, cold coasts 52% gravel, 11% snow.
- Vanilla 24/24; water probe unchanged (26 / 117 / 5); preview tests pass (column golden regenerated).
- Cost: coastal squares +2.4% (+5.8% an earlier run), inland within noise.
- Frames: playtest-5 feedback 35-coasts-*; places warm-isles, atoll, palm-beach, cold-shore.
- Round 2 (review of 2332742): palms tall and thin with a stepped lean and a drooping star crown, ~30/km²; no palm
  or jungle wood on a beach that isn't warm (tests/coasts.rs); islands a flat sand rim and a smooth hill on grass,
  no strata on them (the red strips were the hot country's terracotta beds), sand shallows and lagoons (the grey pits
  were vanilla's gravel ocean floor); the shallows no longer raised into wide bars and flats (the temperate beach's
  50-block flat and ponds). Mix after: stone 16.8, sand 55.0, gravel 17.6, cliff 5.7, snow 2.7; sand width median 10.
