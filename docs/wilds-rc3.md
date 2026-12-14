# Wilds RC3: slag streams and more dramatic vents

Branch `claude/wilds-rc3`, cut from `claude/modpack-synergy` 92c6fa3. Wilds only. No new blocks, no gameplay change, no shaders needed, no downloads.

## 1. Slag streams

James: "lava (slag metal) streams ... Use the same shader tech for the water on the lava to make that work for extra style points."

Lava in the overworld's deep copper caves is drawn as molten metal. A lava block counts as slag when its biome is `ranges:copper_caves`; any other lava is left alone.

**What it looks like** (`data/slag.wgsl`, a full-screen pass over the game's own picture, the same technique as the water look):
- A dark crust broken into plates. They drift slowly down the channel, about 0.22 blocks a second, and the plate middles heave a little.
- Bright orange-yellow seams between the plates, breathing plate by plate. The seams are wider and hotter in the middle of the channel, with fine cracks there too.
- Thin crust glowing through near each plate's edge, a dull red stir under the crust, and an occasional plate still bright from the melt.
- The air up to 3.5 blocks over the slag shimmers. The picture is read back slightly out of place, and something near is never pulled over something far.
- Far off, where a seam is thinner than a pixel, the glow spreads evenly over the crust instead of flickering.

**How it finds the slag** (`src/slag.rs`):
- A worker thread builds a 64×64 map round the player from a client-chunk snapshot, the same way as the far-water map.
- For each column, it takes the first lava top within 10 blocks above to 28 below the eye, but only lava in the copper-caves biome.
- Each cell stores the top's height (a source 8/9 up its block, running lava n/9), the way the slag flows, and how hot it is.
  - The way is the channel's long axis, turned downhill where the slag steps down.
  - Heat is how surrounded the cell is by slag: 1 in the middle, 0 at the edges.
- The map is rebuilt when the player moves 4 blocks, or every 2 s while the chunks under it change.
- It is only built in the overworld, underground, and with the water look setting on.
- In `lib.rs`, `lava_of` reads each block state's lava amount from the engine's fluid state.

**Gating** (`render.rs`): the pass draws only with `frame.look && frame.overworld` and a map holding slag. The Nether's lava, the End, other overworld lava, and lava with the look off get nothing drawn.

**Sound:**
- No new recording is needed. The bank's `mud_bubbles` plays pitched down to 0.62, a slow thick glop, from where the slag is.
- The bank's spring hiss plays at pitch 0.8 as a soft hiss over it.
- `gain::SLAG 0.3`, `SLAG_HISS 0.1`. The slag sits under a vent at hand and under the cave's own sound.

## 2. More dramatic vents

James: "steam vents could be more dramatic".

**Bursts** (`env::vent_burst`):
- Each vent keeps its own beat, set by a hash of its position: a burst every 9–16 s.
- A burst rushes up in 0.25 s, holds for 1 s, and dies away over 1.5 s.
- A clock in `Env` drives it, so it pauses when the game is paused.

**Taller, denser plumes:**
- Between bursts, wisps rise faster and live longer (life 3.5–6 s, rise 1.0 blocks/s, larger).
- In a burst, a bursting vent gets most of the new wisps. They jet up at up to 3.6 blocks/s, bigger and longer-lived.

**Louder hiss:**
- At a burst's peak the vent hiss is ×1.6 (+3.8 dB measured) and 6 % higher in pitch.
- That is still 1–2 dB under the copper cave's own room tone at 4 blocks.

**Steam catches the bulb light** (`motes.wgsl`):
- In a cave, each wisp gathers the light round it once, in the vertex shader: 16 picture samples out to past its edge, weighted toward the brightest.
- So steam by a copper bulb glows its warm colour and never shows the pattern behind it.

**Bounded:**
- Vent steam shares `Kind::Steam`'s budget of 150 wisps per motes-setting unit. It was not raised.
- A burst only fills that budget faster; it does not add more.

## Proof (off-game)

**Wilds dev suite:** 135 passed, 0 failed, 2 ignored. Both ignored tests were already ignored: `engine_check` and the `render_the_cave_river` helper.

**Wilds preview suite:** 95 passed, 0 failed, 1 ignored.

**New tests:**

| Test | What it checks / result |
|---|---|
| `slag::tests::a_copper_caves_lava_is_slag` | A channel's 120 columns are found, top at 59+8/9, the way along the channel, the middle hotter, heard 0.6+ at its side. |
| `slag::tests::lava_anywhere_else_is_left_alone` | The same lava outside the biome: 0 columns. |
| `slag::tests::running_slag_drifts_downhill` | Running lava's top at n/9, the way pointing downhill. |
| `render::tests::slag_is_drawn_only_on_the_copper_caves_lava` (RTX 3080) | Slag: 555,629 pixels changed (30,301 glowing seam, 380,203 dark crust; the rest is the shimmer over it). 462,280 pixels moved a second later, so the crust drifts. **Plain overworld lava 0 pixels, the Nether's lava 0, the look off 0.** |
| `render::tests::a_vent_burst_is_drawn` | Two vents in a dark cave lit by a copper bulb: calm 243 wisp sprites, bursting 274. |
| `motes::tests::a_vent_bursts_now_and_then` | See the next table. |
| `synth::tests::a_vent_bursts_louder_and_slag_bubbles_low` | Vent at 4 blocks: −1.4 dB against the copper cave's sound, bursting +2.4 dB. Slag at hand −7.2 dB, the left ear 1.60× the right. |

**Particle counts** (`a_vent_bursts_now_and_then`, two vents, one minute):

| Moment | Wisps | Height |
|---|---|---|
| Between bursts | about 70 | each dying about 4.8 blocks up |
| Bursting | about 132 | a burst's wisps dying about 9.5 blocks up |
| Most at once, motes setting 1 | 150 (the budget) | |
| Most at once, motes setting 3 | 450 (3 × budget) | |

**Renders** (offscreen, in `C:\Users\James Vickers\AppData\Local\Temp\claude\s\105535281289\scratchpad\wdev3\target\`, not committed because they are 3.6 MB uncompressed each):
- `frame-slag.png`, `frame-slag-later.png`: the slag channel, and the same one second later.
- `frame-vent-calm.png`, `frame-vent-burst.png`: the vents between bursts and during a burst.

## Gaps

- **Block patterns:** the caves session's block patterns for vents and slag channels haven't arrived. Vents are still a copper grate over magma with air above. Slag is any lava in `ranges:copper_caves`.
- **Not seen in game:**
  - The slag map's real-world look: the channel's width, how the shimmer reads in a real cave, and whether the 0.22 blocks/s drift feels right.
  - The burst rhythm.
  - Whether the slag's lava faces sit exactly at the n/9 heights the shader expects.
- **Hidden lava:** lava under a block's overhang, or seen only from the side, isn't drawn as slag. Only upward-facing tops are, plus the shimmer.
- **Calm plumes:** low in a dark cave they are faint until they catch a light. They fade softly into the floor behind them for their first block or two.
- **Look setting:** the slag look depends on the water look setting, which defaults to on. The slag sound plays only while the map is built, which is also when the look is on.
