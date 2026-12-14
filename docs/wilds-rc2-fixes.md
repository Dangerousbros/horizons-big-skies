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

## RC8: the Nether's lava oceans (flat orange plane, dark edges)

**Answer: not ours.** None of the three mods draws, colours or reshapes lava, in the Nether or anywhere else. What draws a flat orange plane is Horizon's own far terrain (LOD), which the pack's setup turns on.

**What was traced:**

- **Wilds' water look** (waves, shoreline, surface pass, `water.wgsl`)
  - It draws only where its water map is wet (`render.rs` `waves_not_drawn`). Lava is classed as lava, never as water (`scan.rs`).
  - James's RC1 log shows the water map "wet false" on entering the Nether (15:05:40) and the End.
  - Wilds has no fluid-colour hook, and no injection into the engine's mesher or LOD.
- **Ranges** has three fluid and far-terrain hooks:
  - `flow_neighbour` (fluid mesher) changes only still water sources by a river (`flow.rs` `lower`); lava is returned untouched.
  - `far_column` (LOD columns) stops at once outside a Continents overworld (`terrain.rs` `far_wet`: `dimension == OVERWORLD`).
  - `far_trees` only places trees.
- **Big Skies** has no fluid or LOD code. Outside the overworld it stops drawing and turns the game's own fog, clouds and weather back on. The log shows "back on" at 15:05:40, when James entered the Nether.
- **Horizon fdc87ae itself:**
  - The far-terrain LOD has no dimension check, so it builds the Nether's far terrain too (`game.rs` `prepare_lod`, `levels.rs` `lod_source_in`).
  - Its mesher draws `minecraft:lava` as one opaque flat face per column top, textured with `block/lava_still` and untinted (`horizon-client-render/src/lod/mesh.rs` `material`). Seen from far off, that is a flat orange plane.
  - The engine's default `lodDistance` is 0. The pack's `tools/setup_home.py` (and `skies/tools/build.py`) sets it to 512, so James's playtest homes have far terrain on. In the Nether that draws the lava sea out to 512 blocks, past where the near chunks and the Nether's fog end. The dark edges fit where the far plane meets the near chunks and the fog.

**What James should test to confirm:**

1. In the same world's Nether, set Options > Video > LOD Distance to 0 (`lodDistance:0`). The plane should go.
2. If it is still there: turn off all three mods (Options > Mods) and visit a vanilla world's Nether with LOD Distance 512. If it looks the same, it is Horizon's own behaviour.

**If the plane is the LOD, the choices are:**

- leave it (it is Horizon's own look with far terrain on);
- have `setup_home.py` not turn LOD on;
- have a glue hook turn LOD off outside the overworld, as Skies already does with fog. That changes an engine setting per dimension, so it is James's call. Nothing is done here.

**Side fix found on the way (sound only).** Ranges' `senses(x, z)` has no dimension check. Wilds' `read_land` used it everywhere, so in the Nether you could hear the overworld map's sea, rivers and springs at the same x and z. `read_land` now reads the map only in the overworld (`lib.rs`).

## Proof

- Wilds dev tests: 127 passed, 2 ignored (`engine_check`, `render_the_cave_river`).
- Wilds preview tests: 93 passed, 1 ignored.
- Full build (`--probe --server-tick`): see the commit message or report. It was run after this doc was written.

## Gaps

- **Not heard in game.** The whir fix is proven on a test tone, not by ear in the river cave.
- **House detection.** The cut-offs (built share 10–30%, 12–20 blocks from the open, 4 blocks of rock) are judgement calls, not tuned in game.
  - A bare hole dug into a hillside, with nothing built in it, still counts as a cave mouth.
  - A house dug more than about 20 blocks into a mountain counts as a cave.
- **Copper caves.** Ranges' copper machinery near the surface (cut copper, bulbs) counts as built. Copper caves are deep, so this should not matter.
- **RC8 is not fixed here.** It is traced to the engine's LOD, not the mods. James's LOD-distance-0 check would confirm it.
