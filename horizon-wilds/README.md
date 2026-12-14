# Horizon Wilds

The life between the landmarks, for [Horizon](https://github.com/horizon-rust/horizon) (the Rust rewrite of
Minecraft: Java Edition 26.3). Wilds fills the gaps in vanilla's ambience: a soundscape that follows you from the
meadow into the trees and down into the cave, undergrowth on the bare ground that bends in the wind and parts round
your feet, and the small things in the air. It adds no blocks, items, mobs or rules: everything is seen and heard on
your client only, on any world or server.

A native mod for the official Horizon launcher (Nightly 2026-11-08, commit `fdc87ae`, the one it is built on), on Horizon's hook points alone: no
fork, nothing of the game's source changed. A companion to [Big Skies](../skies/README.md),
and fine without it. It needs no shader pack, and works under a player's own.

> **Status: 1.0, part of Hydrology 1.0** (with Ranges and Big Skies, each usable alone). It has been played in the real
> game, but not everything in it has been seen or heard there: the waves, the wind in plants and the newest cave sounds
> were tuned mostly on test scenes. See [What hasn't been checked](#what-hasnt-been-checked).

![A test frame: the mod's passes drawn over a stand-in world, not the game](media/test-frame.png)

*Not the game: the mod's own passes drawn by its test over a stand-in lawn (sunlit on the left, in shadow on the
right, a wall standing on it) with a made-up tuft texture. It shows what the test checks: plants standing on the
ground and hidden by the wall, taking the light of the ground they stand on, and the motes.*

## What you get

**A soundscape of real recordings, following the place you stand in.** Every sound is a field recording (138 CC0
files, cut and credited in `mod/api/data/sounds/NOTICE.md`), looped without a seam and mixed from moment to moment:

- *Wind* that swells with the gusts and moans over high, bare ground; leaves rustling when there are trees round
  you, and gusts roaring through them. The same gusts bend the grass, so you hear a gust as you see it cross the
  field. Driving snow in a blizzard.
- *Water*: a brook (a mountain stream up high), a waterfall's roar near or far by its drop (a big fall, 9 blocks
  and over, in a heavier recording of its own; a cascade's step a splash close by), a shore lapping. Streams and rivers sound by their width, each size a recording of its
  own: a small stream babbles, a river rushes, a big one roars with the rush under it (the widths Ranges reports:
  babble to rush from 3.4 to 4.6 blocks, rush to roar from 4.7 to 6.15, so the widest sixth of its rivers roars in
  full); a fast, steep river is heard as a wider one, so a gorge roars where a lowland river rushes. Duller the
  further off and the slower it runs. The widths are Ranges' in the pack; in a vanilla world the blocks show them
  (water much longer than it is wide is a river, source blocks or running: 6 blocks across rushes, the roar coming
  in, 12 roars), and a pond or a lake laps rather than flows. It comes from where the water is, and turns as you turn.
- *Crickets* from dusk through the night, quicker where it is warm; *cicadas* in the heat of the day, in bursts
  with gaps (never a drone); *frogs* near water at night and in the rain. No bed with voices in it repeats in under
  45 s.
- *Birds* by day, with a dawn chorus at dawn: songbirds and woodpeckers in the woods, a chorus over the steppe's
  quiet in the open, crows in the north, the jungle's own day, gulls and egrets on the coast, ducks on still water.
  *Owls* at night.
- *The dry country*, each its own: the **desert** near silence (its still air, sand hissing over the dunes in the
  wind, a hawk or a crow far off now and then, a cricket here and there at night, no insects by day); the
  **savanna** warm (wind through its dry grass, hornbills, guineafowl, spurfowl and weavers calling through the day,
  cicadas in bursts in the heat, a chorus at dusk and dawn, crickets and a katydid at night, and now and then a whole
  night on the Serengeti, an elephant's rumble in it).
- *Caves*: the open-air layers fall away as rock closes overhead, the cave's own air takes their place, drops fall,
  and what is left echoes. Only the land's own rock and soil make a cave: under trees, or in a house built into a
  hillside near the open, you keep the surface sounds. The echo follows the room's size in steps you can't hear,
  never bending its pitch. In Ranges' copper caves the steam vents hiss and, every 9 to 16 seconds, burst with a
  roar, and the slag streams glop and hiss. Under water everything goes dull.
- *Slag* (with the water look on): the lava of Ranges' copper-cave slag streams, and only that lava, is drawn as
  molten metal: a dark crust in plates drifting down the channel over bright, breathing seams, the air shimmering over
  it. The vents' steam jets up in their bursts and catches the bulbs' light. No shader pack needed.
- Rain hushes the birds and the crickets; a pause silences it all.

**Undergrowth.** Grass tufts, ferns, bushes, dry grass, mushrooms and patches of wildflowers on ground vanilla
leaves bare, by biome. They are drawn, not placed: no block is there, so you build, walk and aim through them, and
they are gone from where you put a block. They use the game's own textures (your resource pack's), take the biome's
colour, sway in the wind, lean away from your feet, and rise out of the ground as you approach rather than popping
in. They are lit by the ground they stand on, whatever lights it: the sun, a torch, a shader pack's shadows. That
light is read once a frame for each plant and kept from frame to frame, so a plant keeps its colour while it sways.

**Beach finds** (on by default; "Beach finds: On/Off", `/wilds beach on|off`). Shells (scallops, conches,
cockles), starfish, pebbles, mussels, bits of driftwood and kelp wrack lie on the sand and gravel of a sea beach:
sparse, most along the high-tide line a block or three back from the water and thinning inland, a few starfish at
the water's edge and on the rock round a rock pool. A warm sea's beaches have more shells, pinker and whiter, and
more starfish; a cold sea's mostly pebbles, mussels and wrack; gravel mostly pebbles and cockles. None by a lake or a
river, none on grass. They are drawn, not placed: nothing in the world changes. Each lies where a hash of its block
puts it, so they stay put as you walk; they are lit by the ground under them, fade in from about 44 blocks off, and
work with the waves and the water look off too.

**Motes.** Pollen in the daylight, seed fluff on a breezy meadow, fireflies on warm nights, butterflies near
flowers, gnats dancing over water at dusk, mist lying on a pond at daybreak, glints on sunlit snow, sand lifted by a
desert wind, dust hanging in a cave. In a gust the trees let go a few more leaves, and after rain they drip.

**Wind in plants** (on by default; Options > Mods > Horizon Wilds, "Wind in plants: On/Off"). The wind is seen.
- **The wind.** Big Skies' wind in the pack. Without it, the game's weather: still air when it's clear, a breeze in
  rain, a gale in a thunderstorm.
- **Gusts.** They come as patches of stronger air, wider across the wind than along it, and travel downwind at about
  the wind's own speed. You can watch a gust cross a meadow.
- **The undergrowth** leans downwind as hard as the wind blows. Each plant leans further as a gust reaches it and
  settles after it passes. It sways about its lean and flutters faster the harder it blows. In still air it only
  sways faintly, each plant on its own. Grass bent hard in a storm shows a touch paler.
- **Leaves** let go from the trees round you: a few in still air, more as the wind rises, and in bursts as gusts
  strike. They are drawn with the game's own falling-leaf sprites, so a resource pack's leaves are used too.
  - They take the tree's colour: biome-tinted green, birch and azalea their own greens, pink cherry petals, grey
    pale oak, and red, orange or yellow from the poplars.
  - In still air they fall nearly straight down, swinging as they go. In wind they are carried downwind, flutter
    edge-on and back, and are lifted by the gusts. They land, lie a few seconds and fade.
- **Motes.** Pollen, seed fluff, dust, sand and blown snow ride the same gusts.
- **Off.** Everything is as before.

The game's own grass, flowers, crops and tree leaves don't move. On this Horizon, a mod without a shader pack can
neither move the terrain's vertices nor steer the game's own particles.

**Waves** (on by default; Options > Mods > Horizon Wilds, "Waves: On/Off"). The sea and lakes move. Out on open
water the wind raises its own waves, small on a calm day or a pond, building with the wind (Big Skies' where it
blows, the game's weather where it doesn't), the further it has blown over the water and in a storm. Near a shore,
the swell comes in (from wide water only, the more so near Ranges' sea): its crests slow and bunch as the water
shallows, steepen, pitch forward and break into white water, and on a beach the swash runs up the sand and drains
back, leaving wet sand and a lace of foam. Against rock or a high bank the swell slams into the foot and bursts
white instead. A storm's sea is long and heavy: a swell forty blocks from crest to crest rolling in at a deep sea's
slow pace, the surf about two blocks from trough to crest where it breaks, whitecaps in patches along the crests with
foam trailing behind them, streaks of foam blown out down the wind, spray torn off the tops, and the whole surf zone
churning white, its foam lingering and drifting in. A gust shows as a dark cat's-paw running across the water. The
waves die away toward a wall, and wherever the water round them isn't known yet. Past the moving surface (it moves
for about 30 blocks round you, flattening out by 60) the water keeps the same waves' light and whitecaps out to the
horizon, past the map too, so there is no edge where the waves stop. Rivers ripple along their current at its speed in
several directions at once, never in rows, stand in waves where they run rough and boil at the foot of a fall. Foam
lies on the water in texels sixteen to a block: crests as they break, white water, lace on the sand, flecks and eddy
lines on a river, clumps and torn streaks in rapids; further off, and on a wave's steep face, it is drawn as broken
patches instead, so it can't shimmer or stand in bars. It is all drawn: no block, collision, swimming or boat
changes, and the surface keeps still right round a camera close over it.

**Water look** (on by default; "Water look: On/Off", separate from the waves). A look of its own for all the game's
water, drawn by Wilds over the plain game (no shader pack needed): still, deep water mirrors the sky and the far
shore, more as the angle lowers (the sky the game draws, Big Skies' clouds and all, read off the picture; the shore
found by marching the reflected ray across the world's depth), and stays clear looking down into the shallows, the
bed seen through it, turquoise over sand with the sun's light playing on it. The open sea is a dark blue-green to
navy, darker the deeper it is. A swamp keeps its biome's murky green-brown (each column's tint is the biome's, read
from the game), and is murkier for it. The sun leaves a glitter path, warm and long as it sets; at night the moon
does; under cloud the water mirrors a flat grey and the glitter goes. Rain rings spread on still water. Rivers
run: their ripples and pale current lines are carried and drawn out along the current, faster and plainer the faster
it runs, larger on a big river than on a brook; slow pools stay dark and mirroring; foam lies in lines along the
banks, drawn out by the current; white broken water comes only where the bed is steep or the river narrow, in streaks,
never most of the water. A river looks the same wherever you are on it: Ranges' current is kept by the world's column
it was heard at, so it doesn't shift as the map is made again round you; a river first heard ahead of you starts
running gradually over ten blocks, and the water's patterns and clock are only ever reset with the game paused or no
water near. A calm sea leaves a narrow broken line of foam against rock or a wreck, more as the swell gets up; a pond
or a pool leaves none. A waterfall pours over its lip dark and glassy and turns white within a block, a churning
sheet of broken wavy streaks and droplets rushing down it, faster the lower they are, its sides lit as its front so
a narrow fall reads as a ribbon of water, not a box; the water churns white where it lands, fading out across its
pool; spray and soft mist rise from its foot, more and higher the taller and wider it is. A cascade's steps are
white water, not blue. These come from the game's own falling water, with or without Ranges. Water under a lily pad or a
ledge is the same water as round it, however far in among a ledge's pillars and through hollows in the rock above it
(where it reaches open water at its level, in the near map and the far map alike; a pool in a cave under the land is
left as the game draws it), with foam only where water meets a block at its surface; waterlogged blocks (a wreck's
stairs, slabs and fences, a sunken sign) are water too. Out to the render distance a coarse map of the water
(a column every four blocks, 512 blocks each way) carries its depth and tint on past the near map, so the sea far
off is the same water as near, dark where it is deep and clear only in the shallows, with no edge anywhere, from the
shore or from high up; and all of it stays put in the world as you move, looking the same whether you walk
(the view bobbing) or stand still. Under the water, its surface shows from below: the sky
through a bright window straight overhead, the depths mirrored beyond it, the same waves moving on it, foam dark
against the light, and light lines playing on a sunlit bed. It keeps the game's pixel art (sixteen texels a block,
the water texture's own grain) and the game's own lighting (torchlight, shade and night come from the game's water
under it). Off leaves the game's water exactly as it draws it.

**Water, with the waves and the look off.** The game's own water, exactly as it draws it, with light foam (motes): flecks and
streaks ride a river's current, eddies turn behind rocks, white water spreads from the foot of a fall, surf washes
up the beach and crests and whitecaps roll in at sea. (With the waves on, these motes leave the water to the waves;
the spray off a fall stays.) Hot
springs steam in several plumes of their own strength that rise, curl, thin and drift on the wind, white in the
sun and dim at night, thick in cold or damp still air and nearly gone on a hot dry day (geysers erupt as before).

**Heat shimmer** over desert and badlands is off for now (its shader is kept for when it returns).

## How it fits with Big Skies and shader packs

- Vanilla's weather drives the wilds, and Big Skies keeps vanilla's weather in step with its sky (`/skies sync`),
  so a Skies storm overhead freshens the wind, hushes the birds and wets the leaves.
- Wilds draws on the same render hook as Skies (after the world, before the hand), and each keeps to itself.
- Wilds draws after a shader pack's post-processing (none ships with it: the plants and motes look right on the
  game's own lighting). The undergrowth reads its light off the ground in the picture, so under a player's pack it
  takes the pack's shadows and colours without knowing the pack.
- For shader packs: Wilds gives the wind (direction x and z, strength, the gust of the moment) as `frame.mods[4]`
  and wetness, canopy overhead, rock overhead and 1 as `frame.mods[5]` (Skies writes `[0]` to `[2]`).

## Install

Native mods are compiled into the game by the Horizon launcher, on your computer. They are not sandboxed: building
one is your decision.

1. `python tools\build.py` writes `dist\wilds.hnmod` and the same files unpacked in `dist\bundles\wilds`.
2. Either drop `dist\wilds.hnmod` into the instance's `horizon-native-mods` folder (the launcher's Mods page, Open
   folder) and press Build, or build straight from the folder:
   ```
   horizon-launcher native-build dist\bundles --instance <instance> --trust-native-code
   ```
   The instance then plays the build.

**With Big Skies in the same game:** `python tools\build.py --with-skies ..\horizons-big-skies` also writes Big
Skies' native bundle into `dist\bundles`, and the same `native-build dist\bundles` makes a game with both.

## In the game

Options > Mods > Horizon Wilds has the switches. In chat:

| Command | What it does |
| --- | --- |
| `/wilds` | Says what it makes of where you stand: the habitat, the wind, how many plants and motes. |
| `/wilds on`, `/wilds off` | Turns everything on or off. |
| `/wilds sound <0-100>` | The soundscape's loudness (50 by default; the old scale's 20). It also follows the game's Master and Ambient sliders, and its settings page has "Volume: 50%   +" and "Volume   -", a tenth a click. |
| `/wilds motes <0-200>` | How many motes (100 is as made). |
| `/wilds undergrowth <0-200>` | How thick the undergrowth is. |
| `/wilds reach <16-96>` | How far the undergrowth reaches, in blocks. |
| `/wilds waves on`, `/wilds waves off` | The moving water (on by default). |
| `/wilds look on`, `/wilds look off` | The water's look (on by default). With the waves and the look both off the game's water is left exactly as it is. |
| `/wilds wind on`, `/wilds wind off` | The wind in plants (on by default). Off, the undergrowth and the motes move as before. |
| `/wilds beach on`, `/wilds beach off` | Shells, starfish and the like on sea beaches (on by default). Off, none are drawn. |
| `/wilds waves status` | Each step from the land to the picture, to tell why no waves show: the setting; the column under the player (the first block down that isn't air, with its fluid, y, and the class the mod gives it and why; the ground the map reads there, and the bed under water; and what the map made of it); the map of the water (where it is centred and where the player is; how many of its columns and chunks were read from the client's loaded chunks; columns of still and running water, shore, land, unread columns taken for open sea, and those far from water or unread; when it was made and how long that took; how many chunks the undergrowth's scan holds); whether a map is being made; whether the camera is under water; whether the pipelines were made; whether the waves were drawn last frame and why not; and the last count the shaders kept (pixels of sea drawn, how many of them over the game's own water in the world's depth, how many hidden behind something nearer, pixels of river). Shown in the action bar and written to the log in full. The log also has a line when the pipelines are made, one when the first map in a world is made, and a warning (at most once a minute) when the sea has been drawn for 10 s without finding the game's water in the depth. |

## How it works

```
tick ─┬─ the biome, the hour, the weather, the wind ──► Env ──► the synth's Scene ──► the sound card (its own stream)
      ├─ a worker scans the client's chunks ──► where plants stand, leaves hang, water meets a bank ──► Env
      └─ leaves and drops fall (vanilla's particles)
frame ── the motes move ──► the renderer
world_drawn ── the plants' light ──► undergrowth ──► motes      (after the world, before the hand and the HUD)
```

- `mod/api/src/env.rs`: one reading of the place (`Env`) that everything follows, so the crickets stop when the
  fireflies do.
- `habitat.rs`: what lives where, by the biome's name (a data pack's biomes fall back on the words in their names).
- `scan.rs`: the land scan, on a worker thread over a snapshot of the client's chunks. The undergrowth is the same
  for every player of a world and from one day to the next (it is hashed from the position).
- `synth.rs`, `sampler.rs`, `bank.rs`, `soundscape.rs`, `audio.rs`: the soundscape. It plays on an output stream of
  its own beside the game's (the game's mixer plays recorded events; a soundscape that follows you from moment to
  moment has to be mixed as it is heard). `bank.rs` decodes the recordings, `sampler.rs` loops and places them,
  `synth.rs` mixes them. `tools/sounds.py` cuts them from the sources (docs/wilds-sample-playback-plan.md).
- `motes.rs`, `sprites.rs`: the motes and their sprite sheet (drawn in code, not shipped; its leaf cells are
  replaced by the game's own leaf sprites once the resources are read).
- `beach.rs`: the beach finds, chosen when the water map is made (from its shore distances, its sea and its tint)
  and drawn by the motes' pass lying flat.
- `wind.rs`: the wind in plants. It holds the field of gusts (the same field is in `common.wgsl`, for the
  undergrowth's shader) and the air the leaves and motes ride. It also holds the leaves: where they let go (the scan
  keeps a sample of the open air under every kind of falling leaves), how they fall, drift, land and fade.
- `water.rs`: the water round the player as the waves need it, made on a thread of its own every so often: 128 by
  128 columns, each with its water's surface, the distance to the shore, the depth (the bed under the water, which
  the scan now keeps), the fetch upwind, how far open water reaches, the current, and whether the shore is a beach or
  rock; and each column's water tint (the biome's) and how light its bed is. Water under a lily pad or an overhang
  counts as water where open water beside it stands at its level. Past the map a coarse far map (`FarMap`: a column
  every four blocks out to 512, its corner snapped to 64 blocks so its cells keep their place in the world) gives the
  water's surface, depth, tint and bed, and for a stream how far it falls across its cell, made on another thread
  when the player moves 64 blocks or the chunks change. Where a cell can't tell its water from the land beside it at
  the same height (by a far shore, along a stream), the look relights only the pixels the game drew in the water's
  colour.
- `render.rs`, `mod/api/data/*.wgsl`: the passes (the plants' light, a compute pass; the undergrowth; the motes;
  the waves and the water's look). The water is two passes on the same hook. `look.wgsl`, over the whole picture,
  relights every water pixel the moving surface doesn't draw: running water (ripples and foam carried by the
  current), still water past the moving surface (and past the map: the game's water's top lies 8/9 up its block),
  a fall's face and its mist, and from under the water the surface's underside and the bed's light. `mesh.wgsl`
  draws the still water near again as a grid of half-block cells moved in its vertex shader by `sea.wgsl`'s surface
  (trochoid waves, the swell's shoaling and breaking, the swash), its movement flattening out toward the map's edge
  where `look.wgsl` takes over, shaded the same. `water.wgsl` has what they share: the map, foam, and the look (the
  depth's colour, the mirrored sky and shore, glitter, rain rings, the far field's waves). Both take their light
  from the game's own water under them, so they keep the game's lighting.
  `render/scenes.rs` draws stand-in scenes through them on the GPU for a look (a river, a shore, a hot spring by day
  and night, a swaying meadow, and the waves on a beach in three weathers, a headland, a river, a fast stream and the
  foot of a fall; and the water's look in sixteen places, from a lake by day, at sunset and by night to a swamp, the
  sea calm and in a storm out to the horizon, rapids, a fall and the sea from under it), into `target/scenes`, and
  checks that with the waves and the look off the picture is untouched. It also times the water's passes at
  2560x1417. `render/scenes/saved.rs` does the same over a piece of a real save (`tools/save_scene.py` dumps it:
  every block near the camera, a column every four blocks out to the far map's reach), its water map and far map
  made from the save's blocks as the game's chunks would give them, from places named in a views file, a walk
  among them (`WILDS_SAVED_SCENE`, `WILDS_SAVED_VIEWS`).
  `render/scenes/wind.rs` draws a meadow in still air, a breeze and a storm, blowing two ways, and three trees
  shedding leaves. It checks that the plants lean downwind and harder as it blows, that leaves fall straight in still
  air and stream downwind in a wind, and that with the setting off the gusts move nothing.

## What hasn't been checked

Everything below needs the game, and the game hasn't been run with the mod yet.

- **How it looks.** The undergrowth's light is read off the ground's colour on screen. That should hold under
  vanilla lighting and under a shader pack, but it is the part most likely to need tuning (plants too bright or dull
  against their ground, flicker at a distance).
- **How it sounds.** The levels were balanced by measurement (each place's loudness, the spectrum of each layer),
  not by ear, and nobody has listened to the recordings yet (they're CC0 previews from Freesound and OpenGameArt,
  chosen from their descriptions).
- **The soundscape's device.** It plays on the system's default output. If the game's Options pick another sound
  device, the soundscape doesn't follow it yet.
- **Performance.** Nothing has been measured in the game. The design is light (one instanced draw for the plants,
  one for the motes, a worker for the scan), but that is a design, not a measurement.
- **HDR and linear-light output**, frame generation, and resolution scale below 100% (the depth is read at its own
  size, which should work, untried).
- **The waves and the look in the game.** They were tuned on stand-in scenes on the GPU (an RTX 3080 at 2560x1417:
  about 2.2 ms a frame for both passes over a lake or a stormy sea filling the view, 1.5 for a river or under the
  water, 1.2 at a fall), and on pieces of James's own save drawn the same way (`saved.rs`: 1 to 3 ms by a river
  mouth, the lily pads, an overhang or a waterfall, 3 to 4 looking over a fjord or the sea from 100 blocks up,
  mostly at or below the previous version in the same views drawn together; the readings swing by about a
  millisecond run to run), not in a world. They are drawn after the game's post pass, so they aren't smoothed by
  its anti-aliasing. With a third-party shader pack the colour still comes from the pack's own water, but a pack that
  moves its water's surface itself would disagree with the waves where the two surfaces part; `/wilds waves off`
  then hands the water back to the pack.
- **The wind in plants in the game.** It was tuned on stand-in scenes on the GPU (an RTX 3080, 1280x720), not in a
  world. There, 10,600 swaying plants cost +0.1 to +1.1 ms a frame across two runs. That is a wall-clock difference
  that includes reading the picture back, so it is noisy. 420 leaves take about 0.2 ms a frame on the game's thread,
  in a debug build. The leaves are lit by the day and the picture behind them, not by the game's light levels: under
  a dark roof at noon they may look too bright.
- **With Ranges and Big Skies**, the waves' code (the water map reading Ranges' current) and the wind's (Big Skies'
  wind) have been type-checked against the pack's engine with both mods' mixins applied, not built into the game or
  run with them.

Known limits by design: in multiplayer each player hears their own birds; without Big Skies the wind is the mod's
own, steered by the game's weather; plants don't react to mobs; the game's own plants and leaf particles don't move
with the wind (see "Wind in plants").

## Working on it

Needs Rust (stable, 1.95 or newer, MSVC), the Visual Studio C++ build tools and Python 3.
`tools\cargo.cmd` runs cargo inside the Visual Studio build environment.

- **The parts that don't touch the game** (most of it) have their own tests and a preview, in seconds:
  ```
  tools\cargo.cmd test --manifest-path preview\Cargo.toml
  tools\cargo.cmd run -r --manifest-path preview\Cargo.toml -- preview\out
  ```
  The preview writes the sprite sheet as a picture and, for eleven places (a forest at dawn, a swamp at night, a
  cave...), twenty seconds of the soundscape as a WAV with a picture of its spectrum, and prints how loud each is.
  Listen to those before changing the mix.
- **The whole mod against Horizon's source**, without the launcher: `dev\Cargo.toml` points at a Horizon checkout
  (`..\horizon-native-work\src-fdc87ae`; change the paths there for yours).
  ```
  tools\cargo.cmd check --manifest-path dev\Cargo.toml
  tools\cargo.cmd test  --manifest-path dev\Cargo.toml
  ```
  The test run also validates every shader as wgpu will, and draws a frame through the real passes on this
  computer's GPU over a stand-in world: look at `dev\target\frame.png` after changing a shader. The first run
  compiles Horizon itself (a few minutes, and `dev\target` grows to about 17 GB; delete it when done).
  `src\engine_check.rs` (ignored by default) reads the land with the game's own block states, loaded from a prepared
  resource root as the game loads them, and makes the water map from a saved world's real columns as it would from
  the client's chunks; `tools\save_columns.py` dumps those columns from a save's region files:
  ```
  python -I tools\save_columns.py <save>\region <x> <z> columns.txt
  set HORIZON_TEST_RESOURCES=<launcher>\versions\<version>\.local\horizon-client\26.3
  set WILDS_SAVE_COLUMNS=columns.txt
  tools\cargo.cmd test --manifest-path dev\Cargo.toml --lib -- engine_check --ignored --nocapture
  ```
- **A newer Horizon:** the mod names the hook points' version it needs (`HOOKS` in `tools\build.py`), so the
  launcher builds it on any Horizon at or past it. `HORIZON` there is only the commit it was checked on.

## Credits

MIT License (see `LICENSE`). The bubble model of running water follows Andy Farnell's *Designing Sound*; the
trapezoidal state-variable filter is Andrew Simper's; the pink noise filter is Paul Kellett's. The code is written
afresh.
