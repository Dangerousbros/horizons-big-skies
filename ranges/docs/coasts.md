# Coasts: beaches, islands and cold shores (the coasts pass)

James, on c8aa7d5: the oceans "aren't that interesting"; the coast is "like 90% raw cliffs and 10% just dirt and
grass by the ocean which makes the cool waves look wrong". Wilds now draws breaking waves and surf on the shore, and
they read right only on a real beach. He asked for beaches with palms, tropical islands in the warm seas, and more
variety on the cold coasts.

## Why the coast was rock

`ranges-preview coast-mix` (tools/preview/src/coasts.rs) reads every waterline point (dry ground, 62 or over, beside
the open sea, every 2 blocks over the shore's map cells) inland, away from the water: a cliff where the land stands
8+ over the sea within 6 blocks, else the top block at the waterline (sand, gravel, stone, snow, grass, mud). On
c8aa7d5 four points in five were bare stone, and sand under one in a hundred:

- **A cliff on every coast in a cliffed stretch.** The sea cliffs (`CLIFFED`, a noise over 2000 blocks) stood on half
  the coast whatever lay behind it. On flat lowland a cliff is held to the land inland plus `CLIFF_BACK.1` (1.5): a
  sheer step from a sea deepened at its foot (`CLIFF_FOOT`, y 59) up to y 64.5, everywhere along it. Too low for the
  cliff count, it was steep enough for the rock rule (`surface::slope` over `STEEP`): bare stone.
- **A steep waterline elsewhere.** The shore's raggedness (11 blocks, a 110-block noise) drops the ground into the
  sea 1–2 blocks a block, so the waterline column was steep rock there too.
- **The flush block was the sea's.** Ground between 62 and 63.5 on the sea's side of the map (the top block flush
  with the water) took vanilla's ocean biome, and the shore's own cover skipped it (`land_cover` stopped under 63).

## What changed

- **Cliffs by relief** (mod.rs `CLIFF_RELIEF`). A sea cliff stands only where the land behind it is high: the map's
  height 48 and 96 blocks inland (the higher), none under 10 over the sea, in full over 30. The shore's raggedness
  counts toward it (18 a unit of its noise), so a middling coast is cliffed on its headlands with beaches in the
  bays between, and a mountain coast (the fjords) keeps its walls.
- **Beaches** (mod.rs `BEACH`). Off the cliffs, the ground within about 6 blocks of the sea's level is eased flatter,
  above and below it (the slope at the waterline 0.3 of the land's, the same far from it): the shore shelves gently
  into shallows a block or two deep, and the beach is 10–17 blocks wide (median) where it was 2–7.
- **Shore kinds by climate** (mod.rs `shore_kind`, `SHORE_KIND`, `SHORE_WARM`). The 700-block noise's bounds move
  with the sea's warmth: warm and temperate coasts mostly sand, with shingle, boulder shores and low rock in
  stretches; cold coasts mostly shingle, rock and boulders. Fewer patches of shingle on a warm beach.
- **The flush block is the shore's** (ecology.rs, surface.rs): ground from 62 (a block flush with the water) is land,
  its biome the shore's (a beach), and its cover the shore kind's.
- **Cold coasts** (ecology.rs `COLD_SHORE`): in cold country, stretches where the spruce come down to the water
  (taiga, or snowy taiga, to the shore, a strip of shingle at the waterline), and snowy beaches; the frozen coasts are
  snowy beaches as before. In the cold seas (not the frozen, which vanilla freezes), the shallows along the shore
  are iced over a few blocks out, raggedly, and inlets up to 14 across frozen over (shores.rs, ice).
- **Tropical islands** (isles.rs). In the warm open sea (sea-level temperature over 0.15, all over 0.3; the map 3–8
  and more under the sea), half the 900-block cells hold one: a single island (25–75 across the sand, lobed, a wooded
  hill in two of three), an archipelago of three to six islets, or an atoll (a ring 55–105 in radius about a lagoon
  two or three deep, with motus on it). Each stands in shallows a block or two deep 28 blocks out, falling to the
  sea's floor by 80. Their rims are beaches, their hills the warm country's jungle; vanilla's warm ocean (the hottest
  seas) grows its coral on the shallows. A warm islet is a beach, no longer mushroom fields (that stays for the
  temperate islets).
- **Palms** (shores.rs). On the warm seas' beaches (mainland and islands), in groves with gaps: a palm of vanilla's
  jungle log and leaves (persistent) every few cells, 4 to 10 tall, its trunk curving out down the beach toward the
  water a block to three (one in five straight), a tuft on top and six to eight fronds rising a block, then drooping,
  their tips hanging. Built with the small-scale detail (detail.rs part `shores`), so `RANGES_DETAIL=shores` leaves
  them out.

## Measures

Before = c8aa7d5, after = this pass; seed 20261112. `coast-mix 20261112` (R 7000, ~41 500 waterline points before,
~65 700 after: the gentle shore runs longer), in % of the waterline:

| | cliff | sand | gravel | stone | snow | grass | mud | sand width (median) |
|---|---|---|---|---|---|---|---|---|
| all | 9.7 → 3.5 | 0.3 → 58.2 | 2.2 → 21.6 | 86.9 → 11.5 | 0 → 2.5 | 0.9 → 0.6 | 0.1 → 2.1 | 4 → 13 |
| frozen | 0 → 0 | 0 → 0 | 2.9 → 0 | 96.5 → 0.8 | 0.6 → 98.7 | 0 → 0.4 | 0 → 0 | – |
| cold | 8.4 → 3.4 | 0.2 → 17.2 | 2.0 → 51.6 | 88.5 → 15.7 | 0 → 10.6 | 0.8 → 1.5 | 0.1 → 0.1 | 2 → 9 |
| temperate | 15.1 → 6.5 | 0.2 → 53.9 | 2.2 → 24.1 | 81.1 → 14.5 | 0 → 0 | 1.3 → 0.3 | 0.1 → 0.6 | 3 → 10 |
| warm | 6.4 → 1.7 | 0.3 → 78.1 | 2.1 → 8.1 | 90.4 → 7.8 | 0 → 0 | 0.7 → 0.4 | 0.1 → 3.9 | 4 → 14 |
| hot | 8.4 → 2.0 | 0.4 → 75.3 | 2.6 → 9.5 | 88.4 → 9.1 | 0 → 0 | 0.1 → 0.3 | 0.1 → 3.8 | 7 → 16 |
| low relief | 2.4 → 0.3 | 0.2 → 61.8 | 2.5 → 22.9 | 93.9 → 9.4 | 0 → 2.7 | 0.8 → 0.6 | 0.1 → 2.4 | 4 → 13 |
| middle relief | 27.9 → 18.9 | 0.3 → 39.1 | 1.1 → 13.7 | 69.7 → 26.5 | 0 → 0.6 | 0.9 → 0.7 | 0.1 → 0.5 | 4 → 7 |
| high relief | 66.4 → 61.2 | 0.6 → 5.0 | 1.0 → 9.7 | 31.1 → 23.1 | 0 → 0.9 | 0.8 → 0.1 | 0.1 → 0.1 | 2 → 4 |

(The before column's "cliff" counts only faces 8+ high; the low 1.5-block cliffs on the lowland count as stone.)
The cold coasts' snowy beaches read as snow, their spruce shores as gravel at the waterline. Mud is the warm wet
coast's mangroves, which now reach the shore's flush blocks.

- **Vanilla:** 24 of 24 chunks identical (features_probe).
- **Water** (water_probe): channels not full 26, loose stream water 117 of 34 950, wood in streams 5, as before.
- **Tests:** all preview tests pass (the column golden regenerated).
- **Islands:** in the warm seas of the 14 km square about the centre, about one island, archipelago or atoll per
  1.5–2 km of open warm sea (`ranges-preview isles`). **Palms:** about 110 a km² of warm coast (`ranges-preview palms`).
- **Cost** (tree_probe, decorated chunk ms, each build twice in both orders): five coastal squares (warm isles,
  palm beach, cold shore, a hot island, the temperate beach) 77.9 → 79.8 (+2.4%; +5.8% on an earlier run); five inland
  squares (set A) 106.1 → 94.5, within the machine's noise.

Frames: `ranges-playtest-5/feedback/35-coasts-*` (maps from the preview, scenes from the scene probe, before left).
Places (go.cmd): warm-isles, atoll, palm-beach, cold-shore.

## Round 2 (after the review of 2332742)

- **Palms** (shores.rs): taller and thinner (9 to 13), the trunk stepping over every two or three blocks out toward
  the water (2½ to 4½ blocks over its height, one in six nearly straight), a leaf capping it and a star of five to seven
  fronds 4 long (3 on the diagonals): level with the cap for two blocks, then dropping a block a block, a leaf hanging
  under each tip; a 10-block cell, so about 30 a km² of warm coast where there had been 110. A warm beach grows no
  other tree: the beach's own table (oaks, jungle bushes, the library's old palm form) had hidden them (ecology.rs
  `tree_chance`).
- **No palm in the cold.** What looked like one on the cold shore was the beach table's own trees, which any beach
  could grow: a jungle tree and the Monterey cypress, a coastal landmark (the tall tree with the arched crown). A
  beach that isn't warm grows no jungle wood now, and the cypress, a mild coast's tree, grows on no cold or frozen
  coast (ecology.rs `tree_chance`); the flat-crowned tree left by the ice is a spruce. Test: `tests/coasts.rs` (no palm of either kind under the
  warm class, and no cypress or jungle wood on the cold shore).
- **Islands** (isles.rs `profile`): the ground is laid by the distance in from the waterline, in blocks: a sand rim
  flush with the water at the line and a block over it 6 in (two steps, where the old profile's slow rise over the
  whole island had drawn one-block contour rings in the sand), then the hill rising smoothly behind it on the grass,
  a few blocks to a dozen. No strata, crags, landforms or undercuts on an island; its distance in from its waterline
  stands for the distance to the sea, so sand lies only along the rim (about 9 blocks), grass and jungle inside.
- **The red strips** on the island's and the atoll's rims were the hot country's rock beds, terracotta: where the
  rim's step into the water read as a steep face for the rock rule, and where the mainland coast's shore kinds
  reached onto the island (a rocky shore's bare rock). An island is never a bare face now (surface.rs `slope`), and
  its cover is its own (`land_cover`): sand on the rim and shallows, the biome's ground inside; no landform's rock
  or boulder on it either. A warm sea's shallows (4 deep or less) have a sand floor everywhere (`land_cover`). **The grey pits** in the atoll were its lagoon's floor: gravel, vanilla's
  ocean floor (the lagoon a block or two deep, not vanilla's warm ocean). An island's shallows and lagoon are sand now
  (surface.rs `land_cover`), which also clears the speckle of gravel and sand in the shallows about the islands.
  The red lumps on an island's grass were the hot country's boulders (terracotta): none on an island now. The
  shallows' floor is level a block deep a few blocks out, then two (it had hovered about a block's edge, dithering
  between one deep and two: the speckle in the renders), the lagoon's level two deep (it had dipped in blotches, the
  deep blue pits, and where the sea's own floor stood higher, patches of stone and dirt), and the passes through the ring 3–4 deep, out across the reef. An island stands whole or not at
  all: at the warm sea's edges it had been blended in part with the sea floor, in pits and ledges.
- **Atolls**: the ring wanders in and out and thickens and thins, with one or two passes out from the lagoon; the
  lagoon's floor 2 under the water, sand. (The scene renders draw shallow water over its bed: `scene.py --clear`;
  in the game the lagoon's water is vanilla's, lighter over the sand.)
- **The waterline holds**: the beach's easing keeps each column on its side of the waterline (ground 62), the dry
  side's first block flush with the water. The easing had left wide flats hovering about it, where the map's coarse
  fields (the distance to the sea, a 32-block grid) decided wet or dry: the straight-edged sliver of water on the
  temperate map (not a tile or chunk seam), the ponds behind that beach and the specks of sand in the shallows.
- **Beach width** (mod.rs `BEACH`): under the water the easing reaches about 2.5 blocks down only (a shelf a few blocks
  out, then the sea's own depth), and past the shoreline the coast's raggedness no longer lifts the sea's floor. Eased
  as far as the land, the coastal sea had stood a block or two deep 50 blocks out, every low swell of the raggedness
  a bar of sand in it: the temperate beach's 50-block flat with ponds. (Before this pass the cliffs had sunk the same
  swells at their foot.) The shore's biome and cover reach 10 blocks from the sea, dunes and grass behind; fewer
  patches of shingle on a temperate beach's sand.

After round 2, `coast-mix 20261112` (R 7000, 42 900 waterline points: the bars in the shallows gone): cliff 5.7,
sand 55.0, gravel 17.6, stone 16.8, snow 2.7, grass 2.1, mud 0.2; sand width median 10. Warm 76% sand, cold 48%
gravel and 10% snow; low-relief coasts 61% sand and 0.6% cliff, high-relief 65% cliff. (Stone is up from 11.5: the
exposed stony shores of the steeper western coasts, whose waterline the easing no longer pushes under.) The
temperate beach at -4840 110 (R 600): sand 90%, width median 11. Vanilla 24 of 24; water probe 26 / 117 / 5; all
preview tests pass.

Known: in an atoll's lagoon a few per cent of the floor (about 1 200 columns of the 224-block square at -2266 5011)
is bare stone, at the lagoon's level: no surface rule reaches those blocks (with the ground cover off, vanilla's
does not either). Likely vanilla's preliminary surface level, which the island's lowered floor does not move; not
found in the time given.
