# Wilds RC2 fixes

Branch `claude/wilds-rc2-fixes`, cut from `claude/modpack-synergy` 67180ee (RC1).
These fixes come from James's RC1 playtest notes RC2, RC3 and RC8 and his note on the cave check. All the changes are in Horizon Wilds (`horizon-wilds/mod/api/src`).

## RC2: the whirring, Shepard-tone-like sound at the deep river rush

**What it was.** The echo (`synth.rs`, `Reverb`) is a Freeverb-style bank of comb filters. Each comb's delay is its base length times the room's scale, and the room's scale follows the measured room size (`room.rs`) through a 2.5 s glide. In the river cave the room size keeps changing as you move and as the water moves the rays, so the scale was always sliding.

The comb delays sit inside feedback loops, so a sliding delay re-pitches the tail on every pass, like a tape running at a changing speed. Each pass shifts the pitch a little more. The result was faint tones that rise or fall without end: the Shepard-tone whir. The deep river is the loudest steady input into a big, ringing cave echo, so that is where it was heard.

**The fix.** The echo no longer bends its delays. It runs at a fixed scale (`set`). When the room's scale moves more than 8% (`ROOM_STEP`) from it, a second bank is copied from the first and started at the new scale. The two banks are crossfaded at equal power over 1 s (`ROOM_FADE`), and the new bank then takes over. The echo still follows the room, in steps you can't hear, but never pitch-shifts.

**Proof (off-game):**

- **New test `the_echo_never_bends_pitch`.** A 1 kHz tone goes into a big ringing echo, once in a still room and once in a room swinging ±40%.
  - Before the fix, the swinging room kept 13% of the tail's energy at 1 kHz, against 91% for the still room. The rest had been smeared to other pitches.
  - After the fix, both keep 91%.
- **WAV renders.** The ignored test `render_the_cave_river` writes a WAV of the cave river scene. `WILDS_BENDING=1` gives the old echo and `WILDS_DRIPS=1` adds the drips. The renders are in the shared notes folder, `rc2-whir-wavs/`:
  - `rc-river-old.wav` and `rc-river-new.wav`, with spectrograms;
  - `rc-drips-old.wav` and `rc-drips-new.wav`, with spectrograms.
- **Limits of the WAV check.** The ridge detector found no strong tonal ridge in either river render, because the mix is broadband water noise. In the drips renders the old echo shows faint arcs and the new one faint flat lines, but that difference is not measured. The tone test is the hard proof; James's ear is the final check.
- **Other sources ruled out.** Nothing else deep underground glides in pitch:
  - no recording plays twice at different rates;
  - the wind, sand and grass pitches follow the gusts, but only on the surface;
  - the cave air's pitch is fixed for each kind of cave.

## The cave check (James: trees and houses counted as caves)

James said standing under trees counted as being in a cave, and that the cave sound shouldn't play "inside a house carved into a mountain."

**Why it happened.** There were two causes:

1. The sky check (`cave::cave`) was given the scan's `sky_top`, the first non-air block from the top. Under a forest that is the tree crowns, so the land seemed to stand high all round.
2. `enclosed` counted any solid block straight up as a roof, so planks and glass counted as well as rock.

**What it does now** (`cave.rs`: `natural`, `ray_cover`, `from_open`, `house`, `underground`; used in `lib.rs` `sense`):

- **Thick natural cover overhead.**
  - Nine rays go straight up from around the head. A ray counts only if the first thing it meets that holds the sky off is the land's own rock or soil: stone, deepslate, tuff, dirt, sand, gravel, ores, terracotta, ice, netherrack and the like (`cave::natural`, by block name).
  - Leaves or logs first mean a tree. A built block first (planks, glass, bricks, anything polished or cut, wool, concrete, doors) means a roof. In both cases the ray gives no cover.
  - A ray needs 4 natural blocks (`THICK`) for full cover; 1 natural block gives none.
- **Ground, not tree crowns.** The sky check now reads the ground's top (`ground_top`), which ignores leaves and logs.
- **No house near the open.**
  - Short rays out from the head in 26 directions find the nearest walls, floor and ceiling. If more than 10–30% of them are built (planks, logs, glass, a door, a chest), the place counts as a house.
  - This only applies within about 12 blocks of the open (`from_open`: the nearest place round about where the land is no higher than the head), fading out by 20 blocks.
  - A mineshaft, dungeon or Ranges copper machinery far under the land is still a cave.
- **Combined.**
  - `under` = sky check × cover × (1 − house).
  - `enclosed` = the cover, scaled by how far under the land the head is, × (1 − house), and never less than `under`.

**Kept.** A skylight or a shaft's foot still leaves most rays roofed, so a cave by one is still a cave. A cave mouth with natural walls is a cave two blocks in. The RC4 tests pass unchanged in what they assert (`by_a_pit_or_a_skylight_a_cave_is_a_cave` now runs through `underground`).

**New tests:**

- `only_the_lands_own_rock_roofs_a_cave`: block names, and how cover builds with thickness.
- `under_trees_or_a_roof_is_no_cave`:
  - under trees or any built roof, there is no cave at any sky value;
  - a dug-out under 1–2 blocks of turf is surface;
  - a house dug 1.5 to 10.5 blocks into a hillside, a third of its surroundings built, is surface;
  - a built mineshaft deep under the land is a cave.
- `under_thick_rock_a_cave_is_a_cave`:
  - a deep chamber;
  - a shaft's foot with the middle ray open;
  - a natural cave mouth 2.5, 12.5 and 30.5 blocks in.

## RC3: copper caves a tad too loud

The copper cave's own beds are at 0.6 of what they were, which is −4.4 dB:

- its room tone (`CAVE_MIX` air 1.0 → 0.6);
- its drips bed (0.3 → 0.18);
- its metal creaks (1.0 → 0.6);
- the steam vents' hiss (`gain::VENT_HISS` 0.85 → 0.51).

The vents keep the same balance against the cave's sound, so the vent test's figures are unchanged: −0.3 dB at 2 blocks, −5.7 dB at 9, −19.6 dB at 27. The single drip calls are unchanged.

## RC8: the black void along the Nether's lava sea

James clarified that the flat orange sheet is normal Nether lava. The fault is the **black void along its edges**.

**What drew it: Wilds' water look (`data/look.wgsl`), its guess at the game's water past its map.**

- **The guess.** The look pass shades "every water pixel" over the game's picture. Where it has no map of the water (past the map's edge, or with no map at all), it assumes the game's water by height. Any upward-facing top that sits 8/9 up its block (the game's water height) is taken for water (`past_map`), unless the far map says otherwise. The pass then draws deep still water over it (`still_water`): dark blue, mirroring a dim sky.
- **Why the Nether had no protection.** There is no water there, so:
  - the water map is not wet (the RC1 log: "wet false" in the Nether);
  - the far map has no water, so it was not uploaded (`render.rs`: `f.water > 0`).

  Nothing was known anywhere, so every lava top that came out at 8/9 of a block was painted as deep dark water. Lava sources have the same 8/9 top as water. The tolerance is tight (0.006 of a block) and flat lava is depth-quantised, so it caught the sea's edges and shorelines most: a dark rim.
- **Not the senses map.** Wilds reading Ranges' overworld map in the Nether (below) fed only sounds and the stream-current field. The current field is only used where the water map has water, which the Nether's never does. It drew nothing. The shore darkening, depth tint, foam, waves and moving surface all need the water map to be wet, so none of them ran either.

**The fix (`render.rs`, `lib.rs`).**

- **The new flag.** `Frame` has a new field, `overworld`, set each frame from the player's biome. It uses the biome being glided to, so it switches at once through a portal. The Nether's biomes (nether wastes, crimson, warped, soul sand, basalt) and the End's are not the overworld.
- **What it turns off.** Outside the overworld, `draw` treats the waves and the water's look as off. Wilds then draws no water at all in the Nether or the End: no waves, look, far map, foam or shore. Only the undergrowth and motes, which never touch fluids, still draw.

**New GPU test `nothing_is_drawn_over_the_nethers_lava`** (`render.rs`).

- **Setup.** The test world's ground is raised so its top sits 8/9 up its block, like a lava top. There is no water map, and the waves and the look are both on.
- **Overworld.** The guess redraws 555,461 pixels as deep water. This is the old fault, and it stays in the overworld, where the guess is meant for real water past the map.
- **Nether flag.** The picture is unchanged: 0 pixels differ from the frame with the water off.
- **Renders.** The test writes `frame-lava-guessed.png` (a dark sea over the lawn) and `frame-lava-nether.png` (untouched).
- **The GPU.** It ran on the RTX 3080. With no GPU the test skips, like the existing frame test.

**Also checked:**

- **Ranges:** its fluid-mesher hook changes only still water sources by a river (`flow.rs` `lower`). Its far-terrain hook stops outside a Continents overworld (`terrain.rs` `far_wet`).
- **Big Skies:** it has no fluid code, and it hands fog back to the game outside the overworld.
- **The orange sheet:** Horizon's own lava, drawn by the near mesher and, past the near chunks, by the far terrain (`lod/mesh.rs`: an opaque face textured `block/lava_still`). This is unchanged.

**Overworld lava.** The same guess could darken overworld lava tops in an area with no water within render distance. There the far map, which counts lava as land, was built but never uploaded (`f.water > 0`). It is now uploaded whenever the look is on, so the guess is made only past the far map's edge.

**Sound fix found on the way.** Ranges' `senses(x, z)` has no dimension check. Wilds' `read_land` used it everywhere, so in the Nether you could hear the overworld map's sea, rivers and springs at the same x and z. `read_land` now reads the map only in the overworld (`lib.rs`).

## Proof

- Wilds dev tests: 128 passed, 2 ignored (`engine_check`, `render_the_cave_river`), including the GPU test above.
- Wilds preview tests: 93 passed, 1 ignored.
- Full build (`--probe --server-tick`): see the commit message or report. It was run after this doc was written.

## Gaps

- **Not heard in game.** The whir fix is proven on a test tone, not by ear in the river cave.
- **House detection.** The cut-offs (built share 10–30%, 12–20 blocks from the open, 4 blocks of rock) are judgement calls, not tuned in game.
  - A bare hole dug into a hillside, with nothing built in it, still counts as a cave mouth.
  - A house dug more than about 20 blocks into a mountain counts as a cave.
- **Copper caves.** Ranges' copper machinery near the surface (cut copper, bulbs) counts as built. Copper caves are deep, so this should not matter.
- **The Nether fix is not seen in game.** It is proven by the GPU test, and James should check the lava sea's edges.
