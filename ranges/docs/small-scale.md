# Small-scale detail (after the af98e45 playtest)

James: "the generation also needs more small scale geography features like boulders in plains, glaciers in mountains
and general attention to detail with the small scale generation." The brainstorm is in
`ranges-playtest-5/small-scale-ideas.md`; this is batch 1 of it, built and measured.

## How it is built

The terrain's density lattice is 4 blocks, too coarse for a boulder, a crevasse or a moraine's crest. So all of this
is decoration: one placed feature, `ranges:ground/detail` (a `no_op` placed once a chunk at the local step, before the
trees and plants, in every overworld biome), which the feature hook (`hooks/feature_terrain.rs`) intercepts. Ranges
builds the chunk's blocks there (`terrain.rs` `detail_plan`, `continents/detail.rs`), from the map alone and the
chunk's own generated blocks, so every chunk builds the same body for a feature that crosses chunk borders.

The parts, in the order they are built (`RANGES_DETAIL=off`, or a list such as `RANGES_DETAIL=glaciers,rivers`, leaves
them out, for the measures):

| part | file | what |
|---|---|---|
| shafts | `detail.rs` | vanilla cave-entrance shafts dropping from open ground far down, filled |
| glaciers | `glaciers.rs` | valley and cirque glaciers, crevasses, moraines, proglacial lakes |
| rivers | `rivers.rs` | gravel bars, riffles, log jams, driftwood, margin ice |
| summits | `summits.rs` | blockfields, small tors, snow patches on the flattish high tops |
| scree | `scree.rs` | scree cones at the feet of the walls |
| forest | `forest.rs` | fallen logs, stumps, root mounds, podzol, coarse dirt and moss, mushrooms, glade flowers |
| boulders | `boulders.rs` | strews and erratics (they replace the landforms' 3-a-chunk cobble blobs) |

Vanilla blocks only, and nothing that gives anything away: rock, gravel, ice, logs, mushrooms, flowers.

None of it (but the shafts' fill) is built in a geothermal area or within 3 blocks of one (`detail.rs` GEO_CLEAR,
`geothermal::at`): the areas' kits are built there. Boulders and scree cones also keep their own distance.

## The survey (walking scale, 20261112, before this batch)

Close-up oblique renders of plains, forest, a cold range, a river and a coast (`tools/probe/scene_probe.rs` dumps a
square's decorated blocks; `tools/scene.py` draws them). What there was, and whether it read:

- **Boulder fields**: did not read. Vanilla block blobs of cobblestone, 3 a chunk, only inside the landforms' 10-18
  block field sites (4.6 a km²); the plains had almost none.
- **Erratics**: terrain humps on the 4-block lattice, smoothed into grassy bumps with stony sides; not boulders.
- **Outcrops and tors**: read (stepped rock knobs).
- **Ice tongues**: flat blue and packed ice paint in high hollows, with no thickness.
- **Scoured ridges and scree**: paint (stone, gravel, coarse dirt; gravel and cobble at a wall's foot), no body.
- **Forest floor**: podzol and coarse dirt clearings, vanilla's small fallen logs, huge mushrooms in the dark woods.

## 1. Boulders (`boulders.rs`)

- **Strews**: a 20-block cell holds 0.22 boulders where the country allows them, up to 1.9 where a slow field (230
  blocks) runs high, three times that about the landforms' boulder fields, tors and erratics, a quarter more in the
  cold, less in the groves. The country: none in the wetlands, shores and sea; most on open grass and cold ground;
  0.8 in the taiga, 0.55 in the woods, 0.5 savanna, under 0.3 in jungles and deserts.
- Sizes: the vertical radius 0.75 to 3.35 (most small), the outline 1.1-1.7 times that, lumpy (a noise on its own
  surface), flatter underneath; sunk from half its height to nearly none (the big ones less), standing at least a
  block and a bit out. So single half-buried stones up to 3-block boulders.
- **Erratics**: a 64-block cell holds one 60% of the time on open ground: 3 to 4.8 high radius, perched (its foot
  undercut a little), 4-7 blocks out of the ground, of a rock foreign to the country about it.
- Rock by region (a 1700-block field picks from the suite): stone, andesite, granite, tuff, diorite in the temperate
  country; deepslate in the cold; sandstone and granite in the dry; basalt and tuff in the volcanic. Moss (mossy
  cobblestone) on the north side and top where the country is wet, more in the woods, none in the dry or frozen; moss
  carpet on the wettest tops; weathered patches (cobble).
- Clear of streams, the sea, cliffs' edges, the glaciers and the geothermal patches.

## 2. Glaciers (`glaciers.rs`)

Reworked after the first sheets (the ice was too big and too thick, and filled the troughs).

- **Valley glaciers** lie only in the heads and upper reaches of the cold ranges' glacial troughs (`Column::trough`,
  the trough floor's share from `tile::glacial_troughs`, read at a 14-block noise offset so no edge follows the 32-block
  tile cells): where the trough's floor (the mean of the lowest three of the column and a ring 24 blocks round, so a
  wall never counts as floor) lies over the glacier's line (10 blocks under the snow line, ±10 by a 700-block noise,
  its edge lobed by a small noise moving it along the floor by the floor's fall). The lower troughs stay open.
- Thickness: 7 ±3 at the snout, growing to 16 at most over 45 blocks of height above the line, so the surface falls
  down-valley; across the trough it thins as the root of the way into the floor (a wobbling margin at 0.72-0.97 of the
  floor's share), so it is a little convex and stays under the trough's shoulders. The surface is the mean, 4 blocks
  round, of the ground plus the depth (smooth over the ground's steps), at most 18 over the ground.
- **The snout**: where the line crosses the floor the ice ends in a steep lobed front 4-10 high; the stream under the
  ice comes out at its foot.
- Packed ice, blue ice deep in it, snow blocks on it over the snow line, grit near the snout.
- **Crevasses**: one-block slots across the flow, 8 apart, down to 7 deep (blue ice at their foot), where the ice is 5+
  thick, more where the floor falls.
- **Moraines**: banks of gravel, cobble and andesite, a crest 4 blocks out from the valley ice's edge, up to 2.6 high
  (laterals on the walls, a terminal across the floor), never on a stream or its bank.
- **Proglacial lakes**: below each snout found on a trough's floor (a 64-block cell's stream column with no ice and
  valley ice 6-10 blocks upstream), a lake 8-14 blocks round 13 blocks downstream, at the stream's level there: the
  stream runs into and out of it with no fall. A gravel bank is raised wherever its rim stands lower than its water.
  Pale clay bed. One a glacier.
- **Cirque glaciers**: one at most in a 112-block cell, in its deepest shaded bowl over the line and off the troughs
  (the ground 5+ under its 26-block ring's mean and 2+ under its 12-block ring's, the ring falling to the north): a
  wobbling outline 15-38 blocks in radius (30-76 across), 2-7 thick, only within 9 blocks of the bowl's floor.
- The old ice tongues' paint stays under them (the far terrain draws it).

## 3. Shattered summits (`summits.rs`)

On the flattish high tops (60+ over the sea, within 3 blocks of the highest ground 10 and 22 blocks round, slope under
0.45): the ground turned to rubble (gravel, the country's rock and its cobble) with frost-split blocks on it, one or two
high, thickest where a slow field runs high; small tors (a 40-block cell, 55%, on a top: stacked corestones 2-4 round,
3-6 high, each layer narrower and shifted); snow blocks lying in shaded patches near the snow line.

## 4. Scree cones (`scree.rs`)

Reworked after the first sheets (the cones did not show). In each 24-block cell, the wall or gully foot with the most
rise over it (8+ blocks within 6, looked for on a jittered 4-block grid) takes a cone, if the foot is level (slope
0.35 or less) and the ground out from it, 6, 11 and 16 blocks away from the wall, lies within 3 blocks of its level: so
the cones stand at the feet of cliffs on valley floors, never on ledges part way up a mountain. The apex sits 2.5
blocks into the wall, 0.6 of the rise high (13 at most, so the bigger cliffs' feet are buried 8-13 high); the face
falls concave at the scree's slope, out 6-20 blocks from the foot down the fall line and less across it. Its face is
gravel, andesite, the country's weathered rock, tuff and rock; inside, gravel and rock; under its thin edge the
ground's top turns to gravel (only where the face meets the ground, never up the wall behind); three big blocks
rolled out past the toe. (A grid point is looked at only where a neighbour on the grid, 4 blocks off, stands 4+
blocks over it: the 12-column ring is mostly columns nothing else asks for. 97.5% of the cones the same, 1.5% fewer.)

## 5. Forest floor (`forest.rs`)

In the groves of the woods (forest, birch, dark, taiga, jungle, cherry, pale garden): fallen logs of the wood's own
species (a 12-block cell, 50-90% by old growth, in groves of 0.45+; 4-7 long on level ground, moss carpet on them where
wet or old, a rooted-dirt root plate at the root end, mushrooms beside in the shade); stumps (1.5% of grove columns);
podzol (conifer and old woods), moss (wet) and coarse dirt patches; mushroom clusters in the dark woods and in 45% of
the conifer cells; flowers of the wood's kind in its glades. The trees (species.rs, trees.rs) are untouched.

## 6. River detail (`rivers.rs`)

- **Gravel bars** on the inside of bends (the bed raised to a block under the water near the inner bank where the
  stream is 2+ deep, the bank's ground gravel for 4 blocks up from it).
- **Riffles** where the current runs fast over a shallow bed: cobbles on the bed, stones standing under the water.
- **Log jams** (reworked after James's playtest: the first ones were broad mats of logs two or three deep across
  plains streams, about one every 210 blocks of stream). Now rare: a 96-block cell, 45% of the time, the cell's
  spot kept only if no higher-ranked neighbouring cell has one within 96 blocks; on a small stream (4 wide or less)
  with low dry banks, in a wood: the stand a block and three blocks past both banks a grove (0.5+, not burnt or
  stony, so its trees stand there), and 10 blocks up and down the stream too; a wood's biome (no plain, meadow or
  savanna); none in or by a geothermal patch (its trees are cleared). The spots tried first are where the channel
  narrows (2 wide) or bends.
  - Usually one fallen tree of the banks' wood (forest.rs's log for the biome): from its root end on a bank's first
    dry column across to the far bank's (or a block past it), straight or slanting a block down the flow every 2 or
    3 blocks; a time in three it slants into the stream from its bank and ends in the water. Its torn-up root plate
    (rooted dirt two high) a block out past the root end. Never wider than the stream and a block or two of bank.
  - Where the channel narrows or bends, 3 times in 5: a second log caught against it on its upstream side from the
    far bank part way across, and half the time a short third one on the two along the flow.
  - An old one (1 in 4) is stripped (weathered, bark gone), its root plate mostly gone; the pile's other logs
    stripped half the time. On the tree: moss carpet, or leaf litter, or a fresh fall's crown leaves at its far end.
  - The logs lie on the water (a block over its top block) and on the banks; nothing replaces water, so the stream
    runs on under them. No standing logs.
- **Driftwood** (stripped logs) stranded on the bars.
- **Margin ice** along a cold stream's south bank where it stands over the water and shades it (85% of those columns;
  two blocks out under a high bank).
- The water's surface never moves, and nothing grown lies in it.

## 7. Shafts (`detail.rs` `plug_shafts`)

The two "log columns" hanging under the ground in the river-bend sheet (4880 -4570) were real: vanilla cave entrances
that opened as narrow shafts (1-3 blocks wide) from open ground straight down to y -7 to -11 (and an 18-deep one beside them), drawn by the renderer
down to their floor. Not trees. A dry column with no ground in it, 12+ deep, ringed (8 neighbours 2 blocks out) by
ground or water at least three quarters round, is filled to the median of its neighbours' ground: the top as theirs
(sand, grass or stone), three blocks of sandstone, dirt or stone under it, stone (deepslate under 0) below. A mouth in
a hollow or a hillside, open on a side, stays.

## Measures

Seeds 20261112 and 777 (preview `boulders`, `glaciers`, `terrain`; the probes on stage builds af98e45 and this one).

| | 20261112 | 777 |
|---|---|---|
| Open ground with a 2+ block boulder within 40 blocks (the map's sample) | 63% (open grass 83%, cold 78-80%) | 61% |
| The same counted on a plain square's real blocks (scene probe) | 17% before, 100% after | |
| Cold high ground (100+, cold, within 40 of the snow line) under ice | 1.54 of 12.34 km2 (12%) | 0.99 of 10.46 km2 (9%) |
| The cold troughs' streams: open / under ice | 42.2 km open, 1.8 km under ice (4%) | 36.0 km open, 1.0 km (3%) |
| The cold troughs' floors under ice | 26% of 4.22 km2 | 18% of 3.64 km2 |
| Valley glaciers | 311, 1.42 km2 (largest 0.10 km2) | 257, 0.84 km2 (largest 0.03 km2) |
| Cirque glaciers | 159, 0.11 km2 (largest 0.004 km2, about 70 across) | 182, 0.14 km2 |
| Proglacial lakes (snout, moraine and lake together) | 3 (median 175 blocks of water) | 3 |
| Flat-topped summits counting the detail (the map's own share unchanged) | 25% before, 2% after | 27% before, 10% after |
| Dry openings in the map (pit probe, 1600 square; the detail is decoration) | 228, 33 large: unchanged | |

The first pass had 3.99 km2 of valley ice on 20261112 (2.70 on 777), most of it filling the troughs; now it is about
a third of that and the troughs' streams run open for 96-97% of their length.

Forest floor, a 48-block square each, before (af98e45) and after, columns with a lying log, mushrooms, a root mound,
podzol: dark wood (-2893 7) 6 to 91, 1 to 72, 80 to 156, 0 to 24; taiga (-5553 -4553) 31 to 67, 15 to 28, 2 to 33, 89
to 354.

Water (water probe, 823 chunks on coasts, mouths and rivers, af98e45 to this): loose stream water 143 to 118;
channels not full 28 to 32; wood in a stream's water or on its bed 9 to 5 (the jams' logs lie on the surface, not in
it); everything else the same. The channels not full went 26 to 32 with the geothermal merge, and all six are
geothermal's (26 with `RANGES_GEOTHERMAL=off`): one stream crossing an Iceland patch at 5085 -5561, whose crust lays
tuff and blackstone a block over the bank's grass (78 to 79), 2 over the water at 77. Not the detail. Since fixed in
the kit (the lava field lies flush by the water: features-geothermal.md): 26 again.

Log jams (preview `jam-km`, seed 20261112, the streams' length from a sample every 4 blocks): before, 380 jams on
80.7 km of stream in four 4 km squares, 4.7 a km (one every 210 blocks), nearly all out of the woods; after, 7 on the
same streams (0.09 a km). Over the 16 km square about the origin: 186 km of stream, 7.2 km of it small and through a
wood, 16 jams: 0.09 a km of stream, 2.2 a km of wooded small stream (one every 450 blocks).

Vanilla worlds 24/24 unchanged; the features probe's one Ranges feature the game can't run is the same one as before.

Cost (tree probe, decorated chunks, 1280 a run, three sets of five squares, both orders): set B had gone to +14%
over af98e45 with the geothermal merge. Counted by the map columns each part has computed (deterministic, where the
timings swing 10-20% with the machine's load), the detail doubled them on the cold squares (992 -400: 565k to 1.19M):
the glaciers' ice test reads a ring 24 blocks out and a warp 14 off for every column of the chunk and 7 about it, and
the per-thread column cache (mod.rs `cached_column`) could hold only 16384 columns whatever its size said (its hash
kept 14 bits). Its hash now keeps as many bits as it has slots, and it has 65536 (7.3 MB a generating thread, from
1.8): 471k columns there, fewer than af98e45's. Also: the scree cones' pre-test (above), the glaciers' quick test
refusing a chunk whose samples are all warm or hot (5232 chunks refused in four regions, none with ice or a lake
within reach), and the geothermal checks (the treeline about a patch for every tree placed, the boulders', the
scree's, the detail's) skipped in a chunk no site reaches (`detail::geo_near`, once a chunk). Now against af98e45
(79.2 / 75.5 / 69.2 ms): B 79.8 (+1%), A 72.8 (-4%), C 64.7 (-7%).

The sheets are in `docs/small-scale/`: 1 boulders; 2 and 2b glaciers; 3-4 the summits (its scree panel is the first
pass, superseded by 4); 4 scree; 5 forest floor; 6 rivers; 6b the reworked log jams (a near view with the standing
trunks left out, and the 24-block square about it with the leaves out too); 7 shafts.
