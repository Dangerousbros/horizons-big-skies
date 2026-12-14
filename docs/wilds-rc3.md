# Wilds RC3: slag streams and more dramatic vents

Branch `claude/wilds-rc3`, cut from `claude/modpack-synergy` 92c6fa3. Wilds only. No new blocks, no gameplay change, no shaders needed, no downloads.

## 1. Slag streams

James: "lava (slag metal) streams ... Use the same shader tech for the water on the lava to make that work for extra style points."

Lava in Ranges' slag streams is drawn as molten metal (the caves session's pattern, `ranges/docs/caves.md` section 11 on `claude/ranges-caves-rc3`). A stream is lava in `ranges:copper_caves` with smooth basalt or blackstone beside it, plus the lava joined to that lava (a pool's middle). Any other lava is left alone, including copper-cave lava with no such rim.

**What it looks like** (`data/slag.wgsl`, a full-screen pass over the game's own picture, the same technique as the water look):
- A dark crust broken into plates. They drift slowly down the channel, about 0.22 blocks a second, and the plate middles heave a little.
- Bright orange-yellow seams between the plates, breathing plate by plate. The seams are wider and hotter in the middle of the channel, with fine cracks there too.
- Thin crust glowing through near each plate's edge, a dull red stir under the crust, and an occasional plate still bright from the melt.
- The air up to 3.5 blocks over the slag shimmers. The picture is read back slightly out of place, and something near is never pulled over something far.
- Far off, where a seam is thinner than a pixel, the glow spreads evenly over the crust instead of flickering.

**How it finds the slag** (`src/slag.rs`):
- A worker thread builds a 64×64 map round the player from a client-chunk snapshot, the same way as the far-water map.
- For each column, it takes the first lava top within 10 blocks above to 28 below the eye, but only lava in the copper-caves biome.
- It keeps only lava with a rim block (smooth basalt or blackstone) or a magma fissure beside it, plus the lava joined to that lava across its sides (one block up or down at most).
  - The fissure rule was added after the RC3 cross-check on the merged build (`claude/modpack-synergy` 32f4bb4). Two of the 34 streams there had only tuff beside their lava.
  - Rerunning that check (`rc3_crosscheck.py` against the 32f4bb4 copper dump) with the rule gives **34 of 34** streams found whole, all 34 with their fissure. Vents: 114 of 114; the 4 unmatched are a trial chamber's unaged grates, which are meant to be left out.
- The stream's head is the magma fissure beside its first lava block. The crust drifts away from the head, toward the pool.
- Each cell stores the top's height (a source 8/9 up its block, running lava n/9), the way the slag flows, and how hot it is.
  - The way is the channel's long axis, pointing away from the stream's head. With no head in the map, it points downhill where the slag steps down.
  - Heat is how surrounded the cell is by slag: 1 in the middle, 0 at the edges.
- The map is rebuilt when the player moves 4 blocks, or every 2 s while the chunks under it change.
- It is only built in the overworld, underground, and with the water look setting on.
- In `lib.rs`, `lava_of` reads each block state's lava amount from the engine's fluid state. A table marks the rim blocks: `smooth_basalt` and `blackstone`.

**Gating** (`render.rs`): the pass draws only with `frame.look && frame.overworld` and a map holding slag. The Nether's lava, the End, other overworld lava, and lava with the look off get nothing drawn.

**Sound:**
- No new recording is needed. The bank's `mud_bubbles` plays pitched down to 0.62, a slow thick glop, from where the slag is.
- The bank's spring hiss plays at pitch 0.8 as a soft hiss over it.
- `gain::SLAG 0.3`, `SLAG_HISS 0.1`. The slag sits under a vent at hand and under the cave's own sound.

## 2. More dramatic vents

James: "steam vents could be more dramatic".

**Chimneys** (`scan.rs`): a vent is an aged grate with air over it, over none to two more aged grates, over magma. The steam and the hiss come from the top grate. A four-grate stack is not a vent.

**Bursts** (`env::vent_burst`):
- Each vent keeps its own beat, set by a hash of its position: a burst every 9–16 s.
- A burst rushes up in 0.25 s, holds for 1 s, and dies away over 1.5 s.
- A clock in `Env` drives it, so it pauses when the game is paused.

**Taller, denser plumes:**
- Between bursts, wisps rise faster and live longer (life 3.5–6 s, rise 1.0 blocks/s, larger).
- In a burst, a bursting vent gets most of the new wisps. They jet up at up to 3.6 blocks/s, bigger and longer-lived.

**Louder hiss** (revised after the coordinator found +3.8 dB too quiet to notice):
- At a burst's peak the vent hiss is doubled and 6 % higher in pitch.
- The bank's geyser roar is layered on top at pitch 1.25, from the vent, scaled by how well the vent is heard (`gain::VENT_ROAR 0.85`).
- Between bursts, nothing changes: the copper cave's approved mix is as before.

**Steam catches the bulb light** (`motes.wgsl`):
- In a cave, each wisp gathers the light round it once, in the vertex shader: 16 picture samples out to past its edge, weighted toward the brightest.
- So steam by a copper bulb glows its warm colour and never shows the pattern behind it.

**Bounded:**
- Vent steam shares `Kind::Steam`'s budget of 150 wisps per motes-setting unit. It was not raised.
- A burst only fills that budget faster; it does not add more.

## Proof (off-game)

**Wilds dev suite:** 137 passed, 0 failed, 2 ignored. Both ignored tests were already ignored: `engine_check` and the `render_the_cave_river` helper.

**Wilds preview suite:** 95 passed, 0 failed, 1 ignored.

**New tests:**

| Test | What it checks / result |
|---|---|
| `slag::tests::a_copper_caves_lava_is_slag` | A channel's 120 columns are found, top at 59+8/9, the way along the channel, the middle hotter, heard 0.6+ at its side. |
| `slag::tests::lava_anywhere_else_is_left_alone` | The same lava outside the biome: 0 columns. |
| `slag::tests::a_tuff_banked_stream_is_found_by_its_fissure` | A stream with only tuff beside it: found whole from its fissure and drifting away from it. Without the fissure: 0 columns. |
| `slag::tests::lava_without_a_slag_rim_is_left_alone` | Copper-cave lava in bare rock: 0 columns. A pool joined to a stream: all of it counted. |
| `scan::tests::a_copper_caves_vents_are_found_and_nothing_else` | Chimneys of 2 and 3 grates are found at their top grate; a 4-grate stack is not. |
| `slag::tests::running_slag_drifts_downhill` | Running lava's top at n/9, the way pointing downhill. |
| `render::tests::slag_is_drawn_only_on_the_copper_caves_lava` (RTX 3080) | Slag: 555,629 pixels changed (30,301 glowing seam, 380,203 dark crust; the rest is the shimmer over it). 462,280 pixels moved a second later, so the crust drifts. **Plain overworld lava 0 pixels, the Nether's lava 0, the look off 0.** |
| `render::tests::a_vent_burst_is_drawn` | Two vents in a dark cave lit by a copper bulb: calm 243 wisp sprites, bursting 274. |
| `motes::tests::a_vent_bursts_now_and_then` | See the next table. |
| `synth::tests::a_vent_bursts_louder_and_slag_bubbles_low` | Against the copper cave's own sound: a vent at 4 blocks −1.4 dB, bursting +6.3 dB (+7.7). At 8 blocks −4.8 dB, bursting +3.1 dB (+7.9). At 24 blocks, bursting −9.5 dB. Slag at hand −7.2 dB, the left ear 1.60× the right. |

**Particle counts** (`a_vent_bursts_now_and_then`, two vents, one minute):

| Moment | Wisps | Height |
|---|---|---|
| Between bursts | about 70 | each dying about 4.8 blocks up |
| Bursting | about 132 | a burst's wisps dying about 9.5 blocks up |
| Most at once, motes setting 1 | 150 (the budget) | |
| Most at once, motes setting 3 | 450 (3 × budget) | |

**Renders** (offscreen, in `C:\Users\James Vickers\AppData\Local\Temp\claude\s\105535281289\scratchpad\wdev3\target\`, not committed because they are 3.6 MB uncompressed each):
- `frame-slag.png`, `frame-slag-later.png`: the slag channel, and the same one second later. The render test feeds the map in directly; it doesn't run the rim search.
- `frame-vent-calm.png`, `frame-vent-burst.png`: the vents between bursts and during a burst.

## Gaps

- **Biome condition:** the cross-check dump has no biomes, so the `ranges:copper_caves` condition was only checked in the unit tests.
- **Not seen in game:**
  - The slag map's real-world look: the channel's width, how the shimmer reads in a real cave, and whether the 0.22 blocks/s drift feels right.
  - The burst rhythm.
  - Whether the slag's lava faces sit exactly at the n/9 heights the shader expects.
- **Hidden lava:** lava under a block's overhang, or seen only from the side, isn't drawn as slag. Only upward-facing tops are, plus the shimmer.
- **Calm plumes:** low in a dark cave they are faint until they catch a light. They fade softly into the floor behind them for their first block or two.
- **Look setting:** the slag look depends on the water look setting, which defaults to on. The slag sound plays only while the map is built, which is also when the look is on.
