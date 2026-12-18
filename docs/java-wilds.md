# Horizon Wilds on Java: hand-over

Branch `claude/java-wilds`, from `claude/java-port` 6c60fb3. Everything is under `java/wilds`, except the Wilds rows
(4.3) and Q5 of `docs/java-port.md`. Nothing outside `java/wilds` was changed: no shared API or build files.
`java/wilds/PORTING.md` maps every Rust module to its Java class.

## RC6 playtest fix (2026-12-18)

On 2fb6c6a, which didn't fix James's oasis pool (`feedback\rc6-oasis-still-patchy.webp`, 12378 43 6815): the grey
square still in its middle.

- **Reproduced on his save.** `OasisSaveGameTest` (`-PwildsTests=oasis -PwildsWithRanges -PwildsSave=<folder>`)
  makes a world, closes it, puts a copy of his `level.dat` and overworld regions in its place (copied from the
  Prism instance to a scratch folder; his save untouched), opens it and stands at his spot and angle (12378.5 43.25
  6815.8, yaw 6.4, pitch 23.7). It writes, for every column of the pool (the game's water at y 41), how Wilds draws
  it, and counts the changes of look inside it: there must be none.
- **Cause.** The orchestrator's reading was right. The water map looked for water under a column's top only 24 blocks
  down (`COVER_DEPTH`): the pool lies 33 to 35 blocks under the desert, so under the roof the map had land, and only
  the 64 columns under the 8 by 8 shaft were its water. RC5's rule did make those a cave's (1.00), but they were
  drawn with Wilds' still water and the rest with the game's own water toned as a cave's: two looks, 59 changes of
  look across 159 columns (`rc6_oasis_save_before_results.txt`: its `P` there are land columns, mislabelled before
  the test told pools from land).
- **Fix** (`Water.coveredAt`).
  - Water is looked for 64 blocks under a column's top, so a cave's pool under a thick roof is found. Found at the
    level of the shaft's water and beside it, it joins it (the map's step for a sea under a ledge), and the whole
    pool is one body of the map's water, a cave's (RC5's `oneLook`).
  - Water under a lily pad with air over it is no longer taken for water sealed in the rock (only under two blocks
    of ground): four lily pad columns under the roof were left out without it.
- **Proof.** On his save, the same camera: **0 look changes of 159 columns** (every column the map's water in a
  cave), before 59. Frames `java/wilds/docs/rc6_oasis_save_before.png` (the grey square, as in his shot) and
  `rc6_oasis_save_after.png`; `rc6_oasis_save_game_water.png` is the game's own water there. `CavePoolGameTest`
  still passes (0 changes, steps 5.3 and 5.1); `:wilds:headlessCheck` passed; `:wilds:build` made the jar. No other
  checks run (the orchestrator's scope).
- **Not covered.** A cave's pool with no opening over it at all is still drawn as the game's own water toned as a
  cave's (all of it alike: one look). Water more than 64 blocks under the land's top isn't found (as before past 24).

## RC5 playtest fix (2026-12-18)

On a8175ee. James: DH's water and the shrubs fixed; an oasis cave's pool still drawn with two looks
(`feedback\rc5-oasis-pool-patch.webp`, ranges:oasis_caves, 12369 42 6827): a grey, mirror-like square in its middle,
clear turquoise round it.

- **What the pool is** (read from a copy of his save's region `r.24.13`): surface at y 41, 14 by 14 blocks
  (x 12371 to 12384, z 6817 to 6830), and over its middle an 8 by 8 shaft open to the sky (air from 42 to the top
  of the world). The cave's dark roof round the shaft hid it in his frame. A fresh world of his seed doesn't have the
  cave there any more (Ranges' land has changed since his world was made), so it can't be reproduced at his spot.
- **Why RC4's fix missed it.** RC4 made every column of water in a cave's biome a cave's. His save's biomes at the
  pool's level (y 32 to 47) are `minecraft:desert`; Ranges' `oasis_caves` begins at y 48, 7 blocks over the water
  (F3 shows oasis_caves at his feet because the game blurs biomes between neighbouring 4-block cells). Wilds asked the
  biome at the water, found desert, and the columns under the shaft took the open sky's look.
- **Fix: one look to each body of water** (`Water.oneLook`). The map's still water is joined into bodies (columns
  side by side at one level). Where 40 % or more of a body is under a roof, all of it is a cave's water, the columns
  under a shaft too. A body mostly open (a sea or a lake by a ledge) keeps each column's own, as before. The cave
  biome is also asked 4 and 8 blocks over the water.
- **Proof** (`CavePoolGameTest`, `-PwildsTests=cavepool`; it now counts changes of look inside each pool, pairs of
  neighbouring columns whose caves differ by over a quarter, and requires 0 in both chambers). The plains chamber is
  James's case, a shaft over part of a pool in a biome that isn't a cave's: in a8175ee its caves along the pool's
  middle ran 1.00 under the roof to 0.00 under the shaft, a step of 25.2 in the picture across the shaft's edge
  (`java/wilds/docs/rc4_cavepool_skylight_old.png`). Now: 1.00 on every column, **0 look changes of 165 columns,
  step 5.0** (`rc5_cavepool_shaft_one_look.png`, `rc5_cavepool_results.txt`); the lush caves chamber likewise (0,
  4.9). `:wilds:headlessCheck` passed and `:wilds:build` made the jar; no other checks were run (the orchestrator's
  scope).
- **Not covered.** Water the map doesn't have (pools deep under the land, read as the game's own water) was already
  toned as a cave's everywhere; the far map and unread columns are unchanged (they only matter for open water).

## RC4 playtest fixes (2026-12-18)

Based on `claude/java-port` a20761c (the RC4 build, with RC3's 3136f20), merged in first. James's last three Wilds
items; his frames are `java-playtest-rc1\feedback\rc4-*.webp`.

1. **A cave pool looked different under its skylight** (`rc4-oasis-water-skylight.webp`, ranges:oasis_caves,
   -2424 46 2173): grey and mirror-like under the opening, clear turquoise elsewhere.
   - **Cause.** The water map's "how far in a cave" (`Water.caves`) reads the sky over each column. Under the
     opening it read open sky (0), so that water took the open-air look, the sky's reflection with it; the rest
     read 1 (the cave look). The edge of the opening was a hard edge on the water.
   - **Fix.** In a cave biome every column of water counts as wholly in a cave, sky over it or not
     (`Motes.Terrain.caveBiome`, answered in `WaterMaps` from `Habitat.underground()`: lush, dripstone, deep dark,
     crystal, mushroom, copper, ice, cave river and dry caves, Ranges' oasis caves among them). Outside cave biomes
     a shaft down to a pool is unchanged.
   - **Proof** (`CavePoolGameTest`, `-PwildsTests=cavepool`): two copies of a chamber with a pool and a 6-block
     shaft over half of it, one in plains, one turned to `minecraft:lush_caves`. The step in the water's colour
     across the shaft's edge: **25.2 in plains (as before), 4.7 in the cave biome**; the map's caves along the
     pool's middle are 1.00 on every column (plains: 0.00 under the shaft). Frames
     `java/wilds/docs/rc4_cavepool_skylight_old.png` (plains, the old look) and `rc4_cavepool_cave_biome.png`;
     numbers `rc4_cavepool_results.txt`.
2. **Distant Horizons' water now takes Wilds' look** (`rc4-dh-water-boundary.webp`).
   - **How.** DH 3.4.1's API, from the jars already in the Gradle cache.
     - Before each of DH's render passes (`DhApiBeforeRenderPassEvent`) Wilds copies DH's depth
       (`DistantWater`, `dh_land.fsh`). On Blaze3D DH fires that event three times a frame, every pass marked
       OPAQUE_AND_TRANSPARENT, so the frame's last copy is its land's depth just before its water.
     - When DH lays its picture over the game's (`DhApiBeforeApplyShaderRenderEvent`), Wilds keeps how DH's depth
       runs (its projection's depth row) and its depth texture, which now holds its water too.
     - After Wilds' own water pass, one full-screen pass (`water_look.fsh` built with `WILDS_FAR`) finds DH's water
       (where DH's depth is nearer than its land's copy, and nothing of the game's is in front), works out where it
       is, and shades it with the near water's own `still_water`: its tint and depth colour, the sky's reflection
       (the fresnel sky colour; no mirrored picture, which has nothing to mirror out there), the night's darkening,
       and its small waves. Within loaded chunks it uses Wilds' far map; past that, the biome's tint and a depth
       taken from DH's land under the water.
     - The near water's fade from RC3 is dropped while the far water is drawn (it returns if DH's events stop).
   - **Proof** (`DhWaterGameTest`, `-PwildsTests=dh -PwildsWithDh`, a Ranges sea at render distance 8): far water
     drawn in 30 frames of 20 ticks. The largest step in the sea's colour between 2-block rings round the edge of
     loaded chunks: **day 17.5 before (no fade), 7.1 with RC3's fade, 5.9 now; night 14.9, 3.9, 2.6.** At night the
     near water's last 32 blocks against DH's first 32 are 4.2 apart (66.1 before). By day that figure is 46.3, but
     the colour there runs smoothly ring by ring (every 8 blocks, 120: 28 48 70, 128: 32 50 73, 136: 36 53 76,
     144: 39 56 79): it is the sea paling toward the horizon, not a band. Frames
     `java/wilds/docs/rc4_dh_{day,night}_{before,fade,after}.png`, numbers `rc4_dh_results.txt`.
3. **Shrubs glowed at night** (`rc4-shrubs-glow-night.webp`).
   - **Whose.** Wilds': the dead bushes and short and tall dry grass are Wilds' undergrowth (`FloraPass`, the
     desert and savannah species in `Habitat`), drawn with vanilla sprites. Not Ranges', and not the wind shader on
     vanilla plants.
   - **Cause.** A plant's light is read off the picture of the ground round it (`flora_light.fsh`). Two faults let
     plants be drawn with a stale or missing light:
     - out past the undergrowth's reach a plant has no height, but the wind still leaned its top, so it was drawn
       flat on the ground, with no light read for it (full light);
     - a plant whose ground was hidden kept its last reading for ever, the day's into the night.
   - **Fix.** A plant not grown, or with no light read yet, is not drawn (`flora.vsh`). A kept reading drifts toward
     the picture behind the plant (2 % a frame) while its ground is hidden.
   - **Proof** (`NightShrubsGameTest`, new, `-PwildsTests=shrubs -PwildsWithSkies`): a desert of coarse dirt with
     850 vanilla dead bushes and short dry grass beside a strip Wilds plants, from 34 blocks up as in his frame, at
     noon and midnight. Wilds' plants' light over the game's: **day 0.695, night 0.591 now (night over day 0.85);
     before, night 2.28 (over day 3.19)**, Wilds' plants at 98 against their ground's 27. Frames
     `java/wilds/docs/rc4_shrubs_{day,night}.png`, numbers `rc4_shrubs_results.txt`.

**Checks run for RC4** (only what these changes can touch, as the orchestrator asked): `:wilds:headlessCheck`
passed (the water shader with and without `WILDS_FAR`, both depth conventions, `dh_land`, `flora_light`); the
`cavepool`, `shrubs`, `dh`, `flora`, `water` and `landing` gametests passed, as did `rivers` (with Ranges);
`:wilds:build` made `wilds-0.1.0.jar`. `java\test.ps1` also passed once, before the narrower scope was asked for.
In one full-list run `slag` failed with the same check as RC3's flaky failure ("no glowing seams over a dark
crust"); none of RC4's changes touch the slag, and it was not rerun.

## RC3 playtest fixes (2026-12-18)

Based on `claude/java-port` 235c4e9 (the RC3 build), merged in first. James's third playtest, in Prism with DH on.

1. **A river by spawn with foam on its banks and no flow** (`feedback\rc3-river-no-flow.webp`, 24 81 39, riverwood).
   - **Not Ranges, and not lost currents.** Read offline from his seed (-6103709017890052448, from a copy of his
     save): Ranges' map has the stream there (a channel, current -0.59 0.30, 0.66 blocks a second), and its senses'
     lattice round the place carries it (33 of 441 points on a stream, the nearest -0.587 0.302). His log has no
     "unbuilt map tile" warning, and the senses are only sent once every tile they read is built, so the early
     tile 0 0 never gave Wilds empty currents. In a fresh world of his seed (`RangesRiversGameTest`) Wilds' map has
     all 169 stream columns round the spot as running water, with the current heard. The foam along both banks in
     his picture is running water's own bank foam.
   - **Cause 1: the streaks were too faint on a small, clear river seen from its bank.** The current's streaks
     are a pattern averaged four times along the current and then cross-faded between two carried copies, so its
     values sat near the middle (0.5 ± 0.15): the pale threshold (0.5 to 0.8) lightened by about 8 % at most, and
     the dark one (under 0.45) hardly ever applied. Over a pale, textured bed seen through shallow clear water
     that is invisible. With the lines made five times stronger (a diagnostic run) they showed, as broad blobs.
   - **Cause 2: narrow streams lost their current.** Ranges' current comes on a lattice 4 blocks apart, and a column
     kept it only where the stream's points round it outweighed the points off it. Beside a stream narrower than the
     lattice, most points stand on its dry banks, and they outvoted the stream: the water was drawn as still.
   - **Fix (Wilds).**
     - The two copies are cross-faded keeping the pattern's contrast (by the root of their weights' squares).
     - New fine lines along the current: thin and pale, where the drawn-out pattern crosses its middle (so they are
       lines whatever its contrast), carried by the current, a few to a brook's width (`FINE_LINES` 0.5, half that
       on a big river), let go as they get finer than the pixels. In `water_look.fsh`.
     - A point off the stream votes against the current only where the game has water there (a pond or lake
       beside); its dry bank says nothing (`Motes.Currents.at(x, z, wet)`, used by the water map and the motes).
   - **Proof.**
     - `MotesCheck` (headless): a stream two blocks wide slanting across the lattice keeps its current at 82 of 90
       columns (every point voting: 38); beside a pond, as before (38).
     - `RangesRiversGameTest` (`-PwildsTests=rivers -PwildsWithRanges`): a Ranges world of his seed, at his spot and
       five more rivers, three by spawn and two 1.5 km off. It counts the stream columns Ranges' map has round each
       that Wilds draws as running water, and scores the flow as `RiverMeasure` does.

       | place | running (before → after) | water changing > 12 in 0.4 s (before → after) |
       |---|---|---|
       | 24 39 (his) | 169 / 169 → 166 / 169 | 43.5 % → 52.9 % |
       | -20 77 | 199 / 199 → 199 / 199 | 53.4 % → 72.2 % |
       | 40 -69 | 84 / 94 → 87 / 94 | 47.4 % → 63.9 % |
       | -62 231 | 173 / 173 → 173 / 173 | 49.1 % → 60.6 % |
       | -1660 842 | 74 / 87 → 79 / 87 | (too little water in view) |
       | -1360 600 (a gorge 2–3 wide) | 50 / 77 (fails) → 63 / 77 | 62.6 % → 74.9 % |

     - Frames: `java/wilds/docs/rivers_24_39_{before,after}.png`, `rivers_-62_231_{before,after}.png`. Before, the
       water shows only the bed; after, pale lines run along the current.
   - **Gap.** "Moving" was already high before (the ripples' light moves); what changed is that lines can be seen,
     which these numbers measure only loosely. The frames are the real evidence; James should look at it in game.

2. **Drips in the desert caves and oases.**
   - **Whose:** Wilds'. Ranges' `desert_caves` and `oasis_caves` have "cave" in their names and no other word Wilds
     knew, so Wilds took them for dripstone caves: drips everywhere. Not vanilla's: neither biome has ambient
     additions or mood sounds (their only dripstone link is vanilla's `dripstone_caves` music track), and Ranges
     places pointed dripstone only in its karst country, not in the desert caves.
   - **And the caves' room tone has drips in it.** `cave_air.ogg` has about 20 drip-like clicks a minute (a 10 ms
     window 12 dB over the half second round it, decoded with ffmpeg; `desert_still.ogg` has none).
   - **Fix.** A new habitat, `DRY_CAVE` (a cave named desert, oasis, dune, sand or arid), with no drips
     (`Env.drips` 0), and its own cave sound, `Synth.Cave.DRY`: no cave air, no drip beds, no single drips (all of
     them scaled down by how much of the cave's sound is a dry cave's, whatever the scene says). Its room tone is
     the desert's still air closed in (lower, echoing, at 0.75 of a plain cave's air). Files: `Habitat.java`,
     `Env.java`, `Soundscape.java`, `Synth.java`.
   - **Proof (headless).** `HabitatCheck`: both biomes read as `DRY_CAVE` (and `minecraft:desert` still as the
     desert). `SoundscapeCheck`: both play the dry cave and have no drips. `SynthCheck`, rendered 60 s deep in a
     cave as wet as a scene can be: a dripstone cave 6 drip-like clicks, a dry cave 0, its room tone at half the
     dripstone cave's loudness.

3. **A hard, stepped seam where the near water meets Distant Horizons' far water**
   (`rc3-night-dh-outline.webp`).
   - **Cause.** Wilds' look and waves recolour the game's water out to the last chunk the game draws, and DH's far
     water starts there in its own colour: a step along the chunks' edge.
   - **Fix.** Where DH draws past the game's chunks, both water passes give way over the last stretch of the render
     distance (a quarter of it, 48 blocks at least, ending 24 blocks short) to the picture as the game and DH drew
     it (`dh_fade`, `common.glsl`). The distance comes in `WildsGlobals.eye.w` (unused before): the render distance
     in blocks while DH's rendering is on and not LOD-only, else 0, so without DH nothing changes.
     `DistantWater.java` reads DH's settings through `client/dh/DhWater.java`, loaded only when DH is installed,
     compiled against DH's API jar (the same one Ranges and Big Skies use). Files: `common.glsl`,
     `water_look.fsh`, `water_sea.fsh`, `Render.java`, `DistantWater.java`, `DhWater.java`, `build.gradle`.
   - **Proof (`DhWaterGameTest`, `-PwildsTests=dh -PwildsWithDh`).** Ranges, DH 3.4.1 (the full mod, on the test's
     classpath only, as for Ranges' and Big Skies' DH tests; already in the Gradle cache, nothing downloaded) and
     Wilds, in a Ranges world of seed 20261112. From a hillside over open sea (-135 -4462, looking north, 40 blocks
     over the water), the game's render distance 8 chunks so its edge is in view, once DH has drawn its far land.
     The score: the sea's mean colour in 2-block rings of distance round the chunks' edge (where the view's rays meet
     the sea, over the middle of the picture), and the largest step between neighbouring rings.

     | | before (no fade) | after |
     |---|---|---|
     | day | 16.7 (at 132 blocks: the chunks' edge) | 7.4 (inside the fade) |
     | night | 15.0 (at 132 blocks) | 3.8 |

     Before, the colour jumps from the look's dark teal (33 51 74 by day) to DH's blue (46 63 118) at the edge;
     after, it reaches DH's colour (47 67 121) before the edge and runs straight on. With DH's rendering off, the
     distance passed to the shaders is 0, so the water is exactly as before. Frames:
     `java/wilds/docs/dh_water_{day,night}_{before,after}.png`, `dh_water_night_dh_off.png`.
   - **The test's run.** With DH in the game the client's heap is capped at 3 GB (`-PwildsWithDh` only): on the
     first run, with other sessions' gametests running, the default 4 GB heap left DH's native memory short and the
     game stopped ("Native memory allocation failed").
   - **Gaps.** Not seen with Big Skies at the same time (that run ran out of memory, see above), nor at his own
     render distance; the fade scales with it (a quarter of it). The faded band is the game's own water, so out
     there the near water loses Wilds' look (its colour, waves and foam) over the last stretch before DH's.

   The test asks for 80 % of each place's stream columns running. The few left still are where the game's own
     water is stepped pools or a fall, or the lattice has no stream point within 3 blocks.

4. **Checks run.** `java\test.ps1` passed ("verifyAll: all passed"), with Wilds' headless check. Every Wilds client
   gametest passed: wind, water, motes, beach, flora, river, cavepool and slag; landing with Big Skies; rivers with
   Ranges; dh with Ranges and DH. The slag test failed once in the full run, as in RC2 ("the plain lava's half
   changed 0.137 %" against 0.05 %), and passed on its own rerun. Nothing here touches lava.

## RC2 playtest fixes (2026-12-17)

Based on `claude/java-port` b9eced2 (the RC2 build, which has eb74a35), merged in first.

1. **Plants wobbled hard after landing from a flight.**
   - **Cause.** The sway's phase was the shader's clock (seconds, wrapping hourly) times a rate that follows the
     wind's strength (`1.1 + 1.6 s` cycles a second; the leaves' and the flutter's likewise). The place's wind is
     stronger up high (`Env.skyWind`: up to a quarter more from y 90 to 220), and after landing it eases back over
     a few seconds. While it eases, the phase moves at `seconds × d(rate)/dt` as well as at the rate: an hour into a
     session that is thousands of radians a second, so the plants spun through a sped-up sway. Not the camera: the
     sway uses world positions, and nothing in it follows the player's speed.
   - **Fix.** The phases are run up on the CPU each frame (`Wind.frame`: phase += rate × dt), so a change of
     strength changes only how fast they turn from then on. The shader gets them in the two vec4 slots that were
     unused (`u_WildsClock.w`, the sway's; `u_WildsCamera.w`, the flutter's); the leaves' phase is an exact mix of
     the two (−10/3 of the sway's, 34/27 of the flutter's, which is `2 + 6 s` again). `WindMath` (the Java twin)
     matches. Files: `Wind.java`, `WindMath.java`, `WildsUniforms.java`, `wind.glsl`.
   - **Proof, headless (`SwayCheck`).** An hour in, the wind eased from a gale (1.0) to light airs (0.15): a grass
     top moves at most 1.43 blocks a second, against 3.97 in a steady gale; a leaf corner 0.31 against 0.67. On the
     old code the same check fails: 10.06 against 4.24, and 4.73 against 0.74.
   - **Proof, in game (`LandingGameTest`, `-PwildsTests=landing -PwildsWithSkies`).** Three blocks of leaves before a
     white wall. The camera flies straight up to y 160 until the wind there has strengthened, and drops straight back
     to the same place and look, the clock an hour in. It measures how much of the leaves' outline changes from one
     tick to the next for 0.6 s after landing, and the same with a camera that never moved in a steady wind as
     strong as the one up high.

     | | strength (ground, up high, 0.6 s after landing) | outline changing a tick, after landing | the same, still camera, steady wind |
     |---|---|---|---|
     | old code | 0.40, 0.52, 0.47 | mean 40.5 %, most 61.0 % | mean 21.3 %, most 25.9 % (fails) |
     | fixed | 0.53, 0.67, 0.59 | mean 27.6 %, most 40.1 % | mean 28.6 %, most 35.6 % (passes) |

     (Short grass first, tracked by its middle: it showed nothing either way, because its sway runs along the wind,
     here toward the camera; leaves tremble every way.)

2. **Oasis cave water looked weird** (`feedback\rc2-oasis-water.webp`, 2418 54 2040).
   - **What the pool is** (read from a copy of his save's region `r.4.3`): surface at y 50, three deep almost
     everywhere, its bed pale sandstone round the rim and dark mud, clay and sand in the middle; mostly 13 to 16
     blocks under the rock, 46 of its 161 columns open to the sky through a shaft.
   - **Cause.** The game's water is clear, so it shows the bed block by block: pale over sandstone, dark over mud,
     with square edges. Wilds' cave tone (`in_cave`) then kept each pixel's own light, lifted it by a third
     (`× 1.2 × 1.1`), and cut the water's saturation to 0.43 of the game's. The result was the bed's blocks in grey,
     the pale ones near white: it read as stone, not water. The part under the shaft keeps the open-water look,
     which is the teal end of his picture.
   - **Fix.**
     - A pool's light is its surface's round about, not one pixel's: `pool_light` (in `water.glsl`) takes the mean of
       the pixel's own light and sixteen points on the surface 0.9 to 3 blocks round it. A point counts where the
       map has water (whatever the bed makes of the game's colour), else where the colour is the water's, and not
       where something nearer stands in front.
     - Used by both water passes. The test's pool, open to a shaft as his is, is taken by the map as its own still
       water and drawn on the waves' surface mesh by `water_sea.fsh`, not by `water_look.fsh` (shown by a diagnostic
       run: changing the look pass's pool light changed nothing there). His is most likely the same; both passes are
       covered either way.
     - Flat cave water keeps 0.7 of the game's saturation (falls still 0.43), gets no lift (× 1.0; falls still ×
       1.1), and its streaks are calmer (0.85 to 1.15 of the game's light, not 0.55 to 1.5).
     - A cave pool the map doesn't take as its own (under the land) now blends how far in the cave it is between
       its columns, counting only columns of the same pool (`pool_cave_at`); before, it was read per column, a step
       at every block edge where a shaft lights part of it.
     - Files: `water.glsl`, `water_look.fsh`, `water_sea.fsh`.
   - **Proof (`CavePoolGameTest`, `-PwildsTests=cavepool`).** A pool built as his is: three deep, a sandstone rim, a
     ragged mud middle, in a stone chamber lit by glowstone, a shaft open over its far end. It is seen from its edge
     with Wilds' water on, and off (neither the look nor the waves' surface: the game's own water). Patchiness is the
     deviation of the surface's light blurred over a block's width.

     | the pool's surface | patchiness | light | saturation |
     |---|---|---|---|
     | the game's own water | 11.43 | 61.1 | 0.402 |
     | old code | 11.43 | 58.4 | 0.171 (fails: 0.43 of the game's) |
     | fixed | 3.28 | 52.4 | 0.281 (passes) |

     The test asks for a fifth less patchy than the game's, no brighter, and at least 0.65 of its saturation.
     Frames: `java/wilds/docs/cave_pool_{game,before,after}.png`.
   - **Gap.** The scene is built, not his cave: it was not rendered with his save (the client gametest runs a flat
     world). It repeats his pool's case (three deep, a pale rim and a dark middle, a shaft over part), not its
     surroundings or its light.

3. **Checks run.** `java\test.ps1` passed (headless check passed). Every Wilds client gametest passed, with the
   landing test also passed with Big Skies. The slag test failed once in the full run: "the plain lava's half changed
   0.154 %" against its 0.05 % bound. It passed on a rerun (0.000 %). Nothing in this change touches lava or the
   slag pass, so I take it as an occasional flake in that check (the lava's own texture moving 3.4 % between its
   frames).

## RC1 playtest fixes (2026-12-17)

Based on `claude/java-port` f94f68c (the RC1 build), merged in first.

1. **Sound quieter than Horizon.**
   - **Not the sliders.** RC1's `options.txt` has every sound category at 100 % (Horizon's playtest: master 85 %). Neither game saved a Wilds volume, so both use the default 50 %.
   - **Not the recordings.** The `.ogg` files are byte for byte the same.
   - **The new `LoudnessCheck`** renders every soundscape preview twice: through the Rust's mix (MixSim) and through OpenAL Soft itself (a loopback device set up as the game sets up its own: HRTF off, the output limiter on). It found two losses on Java:
     - **The cave echo:** the EFX reverb's default gains (0.32 overall, 1.26 late) left the echo about 16 dB under the Rust's. A cave was 5.3 dB quiet in all.
     - **Centre panning:** OpenAL Soft pans a sound straight ahead at 0.596 each ear, 1.5 dB under the Rust's equal power.
   - **Fixes:**
     - The reverb's gains are now 1.0 and 2.8 (`Echo.REVERB_GAIN`, `LATE_GAIN`).
     - Each voice is placed by OpenAL's measured panning table, with its gain made up to the same power (`audio/Panning`).
   - **Now:**
     - Open-air places are within 0.1 dB of the mix the Rust means.
     - **A third loss, found after the first commit:** the panning table missed a voice exactly straight ahead (cos/sin rounds a hair over 1), so a centred voice got no make-up. Shore, swamp-night, storm-beach, cliff-coast and geyser-basin were 0.6–1.4 dB quiet because of it. The make-up also no longer reaches the echo send: the echo is heard from all round. Every place is now within 0.1 dB, the cave included.
     - The check fails past 0.5 dB, and checks the straight-ahead make-up (gain 1.187). It is part of `headlessCheck`.
2. **Wind bends too far.**
   - **Not the maths.** The shader's maths is Horizon's `flora.wgsl`, line for line, in blocks.
   - **The stiffness was Java's own.** Horizon sways only its undergrowth, by `habitat.rs` `Species.sway`: grass 1, fern 0.8, flowers 0.5, bushes 0.25–0.35. Java had flowers and tall flowers at 0.8, and crops, saplings and bushes at 0.55.
   - **The gust was Java's own too:** a sine swell, where Horizon reads the place's `env` gust.
   - **Fixes:**
     - The stiffness is now 1 / 0.8 / 0.5 / 0.3. Ferns and large ferns are 0.8, and every flower is 0.5 (`PlantKinds`, `wind.glsl`, `WindMath`).
     - The gust follows the place's wind when Wilds reads it.
   - **Proof:** `SwayCheck` checks that a stiff wind bends grass, fern, flower and bush tops 0.254, 0.203, 0.127 and 0.076 blocks (1, 0.80, 0.50, 0.30).
3. **Plants sway underground.**
   - **The cause:** Horizon's plants only grow under the open sky, but Java's shader swayed every plant.
   - **The fix:** the sway is now scaled by the vertex's sky light, `smoothstep(5, 11, sky)`. There is none in a cave (sky light 0–5) and all of it in the open (11–15).
   - **Proof:**
     - `SwayCheck` checks the sky-light scaling.
     - `ShaderPatcher` refuses a Sodium shader without `_vert_tex_light_coord`.
     - The wind gametest roofs the field (`wind_roofed.png`, lit by night vision) and measures it in a gale: 0.00 % of pixels change, while the open field changes 12.6 % (wind off: 0.00 %).
4. **River flow subtler than Horizon.**
   - **The code is the same.** `water_look.fsh`'s running water is `look.wgsl` number for number, and its inputs match Horizon: the clock, Ranges' current lattice, `Motes.current` and the running columns.
   - **Measured** (`RiverFlowGameTest` builds Horizon's preview rivers in the game; `java/wilds/tools/RiverMeasure.java` scores those frames and Horizon's preview frames the same way):
     - **The scenes:** `waves-river-fast` (2.4 blocks a second) and `waves-river` (calm, 1.1 blocks a second, round a boulder), four frames 0.4 s apart, over the water only.
     - **Horizon's preview frames** were rendered offline from a scratch copy of the Rust `scenes.rs`, changed only to save every frame. The Rust tree was not touched.
     - **The table** (spread: the light's standard deviation over its mean; moving: the share of water pixels changing by more than 12 levels in 0.4 s; foam: the share of white pixels):

       | | Horizon | Java before | Java after |
       |---|---|---|---|
       | fast: spread / moving / foam | 0.278 / 32 % / 12.1 % | 0.309 / 59 % / 6.3 % | 0.321 / 66 % / 7.3 % |
       | calm: spread / moving / foam | 0.229 / 10 % / 7.3 % | 0.297 / 22 % / 2.9 % | 0.301 / 40 % / 3.7 % |

   - **So Java was not weaker by these measures. Two things made it read less plainly:**
     - Java's water is paler: it reflects more of the sky, so its light averages 89–114, where Horizon's averages 77–86. The current's pale streaks barely stand out from it.
     - The bank foam is about half Horizon's. Part of that comes from the gametest's smaller frame (960×540), where fine foam fades sooner.
   - **The tuning (Java only, at James's request, the look kept):** the current's streaks are twice as strong (`FLOW_LINES`) and the foam along the banks is 40 % fuller (`FLOW_BANKS`), in `water_look.fsh`.
   - **The frames:** `river_{fast,calm}_{horizon,before,after}.png`.
5. **`Invalid path in mod resource-pack wilds: wilds:sounds/NOTICE.md`.**
   - **The cause:** resource paths must be lower case.
   - **The fix:** the credits moved to the jar's root as `NOTICE-sounds.md`. `BankCheck` still checks every recording's CC0 row there.

## What was ported

| Rust (`horizon-wilds/mod/api/src/`) | Java | Checked by |
|---|---|---|
| `lib.rs` | `horizons.wilds.Wilds` (State, Settings, tick, frame, sense, read_land, read_sky, look_at_the_land, hear_water, shed, rest, forget, rebase_unseen, status), `client.WildsClient`, `client.WildsHost` | `LibCheck` (rebase tests, settings, fog, a minute of a made-up meadow) |
| `env.rs`, `cave.rs`, `flight.rs`, `habitat.rs`, `rivers.rs` | `horizons.wilds.env.*` | `EnvCheck`, `CaveCheck`, `FlightCheck`, `HabitatCheck`, `RiversCheck` |
| `scan.rs` | `scan.Scan`, `client.LandScan`, `ChunkSnapshot`, `BlockClasses` | `ScanCheck`, `BlockClassesCheck` |
| `water.rs`, `water.wgsl`, `sea.wgsl` | `water.Water`, `client.WaterMaps`, `client.render.WaterLook`, `SeaMesh`, shaders `water_look`, `water_sea` | `WaterCheck`, `WaterShaderCheck`, `WaterGameTest` |
| `beach.rs` | `beach.Beach` (drawn by the motes pass) | `BeachCheck`, `BeachGameTest` |
| `motes.rs`, `sprites.rs`, `volcano.rs`, `motes.wgsl` | `motes.*`, `client.render.MotesPass`, `SpriteSheet` | `MotesCheck`, `SpritesCheck`, `VolcanoCheck`, `LeavesCheck`, `MotesGameTest` |
| `slag.rs`, `slag.wgsl`, with the 1.0.1 fix dddb89b | `slag.Slag`, `client.slag.SlagMaps`, `client.render.SlagPass` | `SlagCheck`, `SlagGameTest` |
| `soundscape.rs`, `synth.rs`, `sampler.rs`, `room.rs`, `bank*.rs`, `audio.rs` | `audio.*`, `client.audio.*` (Minecraft's sound engine, Q2) | `BankCheck`, `SamplerCheck`, `SoundEngineCheck` and the synth checks |
| `wind.rs` | `Wind`, `WindMath`, the Sodium shader patch (the proof) | `WindCheck`, `WindInPlantsGameTest` |
| `lib.rs` `plant`, `render.rs`'s plant pass, `flora.wgsl`, `light.wgsl` (the undergrowth) | `Wilds.plant`, `Wilds.Plant`, `client.render.FloraPass`, shaders `flora`, `flora_light` | `FloraCheck`, `FloraGameTest` (branch `claude/java-wilds-flora`) |
| 138 CC0 recordings | `assets/wilds/sounds` (OGG), credits in `NOTICE.md` | |

**How it draws (Q5):** one mixin after `LevelRenderer.render` in `GameRenderer.renderLevel` (Horizon's `world_drawn`).
The main target's colour is copied, and Wilds' passes read it with the depth: the water look, the sea, the slag, then
the motes and beach finds. This comes after Big Skies' sky pass, as on Horizon; both sessions agreed.

**Reading the other mods:** Ranges' senses come through `land.Land` and Big Skies' weather through `land.Sky`. Both
are optional; `:pack-tests:degradedAlone` passes. The fog fix from `modpack-synergy.md` row 30 is ported: env.fog is
the larger of the fog and the sea fog weighted by how near the sea is. In fog, far motes fade by 0.7 × fog, and the
undergrowth's reach drops by 0.55 × fog. Wilds never reads vanilla `FogData`, which Big Skies pushes out.

**Settings:** on, sound, motes, flora, reach, waves, look, wind and beach are kept in `config/wilds.properties`.
The `/wilds` commands are as in lib.rs, plus `/wilds wind …` and `/wilds sound …`.

## Evidence

All the client gametests passed in **one run** (`:wilds:runClientGameTest`: wind, water, motes, slag, beach, flora), and
no pass ever broke. A second run, `-PwildsTests=water,flora -PwildsWithSkies`, loaded Big Skies as well and passed. The
runs were on an RTX 3080, under Vulkan, at 960×540. Pictures and results are in `java/wilds/docs/`.

| Scene | Picture | Result | Wilds' GPU time |
|---|---|---|---|
| Calm lake | `water_lake_on.png` / `_off` | 98.2 % of the change is on water, 100 % with the swash | 0.47 ms |
| Rough sea at a shore | `water_sea_on.png` / `_off` | Waves and breaking foam; 17.1 % moves between frames (0.06 % off) | 0.41–0.43 ms |
| River | `water_river_on.png` / `_off` | 135 running columns; 3.26 % moves (0.62 % off) | 0.32–0.33 ms |
| Beach with finds | `beach_finds.png`, `_close`, `_off` | 37 finds of 7 kinds, all on the sand | 0.25 ms (finds add 0.015) |
| Undergrowth, on and off | `flora_on.png`, `_off`, `_fog`, `_top_on` | 3,168 plants; 92.7 % of the change is on grass; 10.6 % sways in half a second (0.09 % off); in fog the far rows drop from 20 % to 1 % | 0.044 ms |
| Motes: meadow by day / night, a stream | `motes_*.png` | Pollen, fluff, butterflies, fireflies; foam at the stream | 0.06 / 0.09 / 0.5 ms |
| Slag in a copper cave | `slag_*.png` | 51 of 51 copper-stream columns; plain lava is untouched and never drawn blue | +0.028 ms |
| Wind in plants | `wind_*.png`, `wind_roofed.png` | 13.5 % sways (0.01 % off); after RC1's stiffness 12.6 %, and 0.00 % under a roof | |
| With Big Skies: sea, undergrowth | `skies_water_sea_on.png`, `skies_flora_on.png`, `skies_*_results.txt` | Status reads "sky from big_skies"; Wilds' water and plants draw over Skies' sky and clouds, as on Horizon | (capped run) |

- **Render-thread cost:** under 0.1 ms mean in every scene.
- **Frame times in the results:** the frame times of about 33 ms in some scenes are the gametest window's frame cap,
  not Wilds' cost. In those capped stretches the GPU clocks down, and Wilds' GPU timestamps read 2 to 5 times higher
  than in uncapped stretches of the same scene. The table gives the uncapped figures. Horizon's undergrowth cost
  was +0.1 to +1.1 ms for 10,600 plants at 1280×720.
- **The limiter** (`LimiterCheck`): with every layer at 100 %, the estimated peak is 0.80, the limiter stays at 1 and
  the output is unchanged. When overdriven 4 to 100 times, the estimate is held at 0.900. A storm at sea by a falls
  at night (25 voices) stays at gain 1 at 100 %, and a meadow at noon is never touched. On a real OpenAL device,
  25 sources ran with no error and every applied gain matched.
- **The headless check** (`:wilds:build`) passes.
- **`java\test.ps1`** on the final tree, after merging `claude/java-port` with Big Skies: passed (verifyAll: all passed; vanillaUnchanged 24/24; serverTick mean 2.15 ms, p99 9.74 ms, max 15.59 ms, 0 over 50 ms; degradedAlone and degradedTogether pass; headless check passed).

## Gaps

- **The undergrowth** is drawn as on Horizon, with three changes forced by 26.4:
  - The sprites come from the block atlas (a corner rectangle per plant), not a texture array.
  - Each plant's light, read off its ground, is a render pass into a texture with one texel per plant (26.4 has
    no compute shaders). Two such textures swap each frame. Only Vulkan was checked.
  - The depth tests compare distances, not reversed depths.
  
  The other gametests switch the undergrowth off, because it sways between their screenshots. It has not been seen
  with a resource pack, under Iris, on OpenGL, or in a Ranges world.
- **Sound never heard.** Nobody has listened to the soundscape in game. James's listening list is
  `java/wilds/docs/listening-checklist.md`.
  - 23 layers are within ±4 dB of the Rust.
  - Fades move in 50 ms steps.
  - **The limiter** works on the voices' gains once a tick, not on the samples as Rust's did, because OpenAL does
    the mixing. It acts on an estimate of the mix's peak, made from each recording's measured level (`Synth.Limiter`,
    `BankPeaks`). The estimate is cautious: overdriven past the settings' maximum, it turns the mix down further
    than needed. In caves the game's echo can peak above the estimate, though cave mixes stay far under the limit.
  - `env.water` stays 0 at a stream, as on Horizon, because the stream is heard through the river voices.
- **Left for the merge (the orchestrator's):** Ranges' currents in `WaterMaps`, and gametests with all three mods
  loaded.
- **Changed blocks.** Horizon told Wilds which chunks had changed. On Java, a `ClientLevel.sendBlockUpdated` mixin
  stands in for that. The slag map is also remade when the player moves 4 blocks.
- **One deviation from lib.rs:** without Ranges, the foam comes from the game's own running water. lib.rs had none.
- **Iris and OpenGL** are untested; all runs used Vulkan.
- **Not ported from the Rust tests:** the bend test (`the_crust_holds_together_where_a_stream_bends`) and the
  save-dump slag test, which needs James's RC3 dump.
