# Big Skies on Java: hand-over (2026-12-16)

Branch `claude/java-skies`, from `claude/java-port` 6c60fb3. Not pushed.

Commits:
- a37b611: render path proved (Q1).
- 02d8413: sim and shaders.
- a1cb701: mod core, land, both halves of the glue.
- 1b51d32: hand-over draft.
- c2c7097: the gametest can reach the sky.
- bd22729: settings page, console `/skies`, the Iris check, Horizon's fog and sky colour.
- 80aa952: the console command's argument type.
- This document's commit.

## What is ported
- **Sim** (`sim.rs`, `noise.rs`) to `horizons.bigskies.sim`.
  - It is bit-identical to the Rust: 1538 of 1538 golden lines over seven game days.
  - `rust-probe/` writes the golden file, using fdlibm trig as Java's StrictMath does.
- **Shaders:** `skies.wgsl` `fs_half`/`fs_join` became `skies_half.fsh`, `skies_join.fsh` and `include/skies_common.glsl`.
  - They compile to SPIR-V for both depth conventions.
  - A line-by-line review against the WGSL (cloud data reads, `atmosphere`, `lights`, `density`, `cloud_light`, `clouds`, `shade`, `finish`) found no differences.
- **Mod core** (`lib.rs`) to `Skies`, behind `SkiesHost`. `Falls` (`falls.rs`) and `SkyLand` (`land.rs`) are ported too. The land.rs tests run as `LandCheck`, 7 of 7.
- **Server half** (`server/SkiesServer`):
  - the world key (request 7);
  - weather commands from the host only;
  - climate slices of 400 µs a tick through Ranges `readBuilt`.
- **Console `/skies`** (`server/SkiesConsole`):
  - `/skies` from the console, a command block or a function is queued, and the host's sky runs it on its next tick. This is Horizon's `SERVER_COMMANDS`.
  - The words that change the weather are an operator's.
  - A dedicated server answers that each player's own game draws the sky.
- **Client half** (`client/SkiesGlue`):
  - Fabric payloads;
  - the world folder, with the `server-without-big-skies` fallback;
  - column reads from the client's own chunks (a Java change: falls, rain cover and snow work on any server);
  - vanilla clouds off while the sky draws.
- **Mixins:**
  - vanilla rain drawing is skipped;
  - the fog is cleared as Horizon's `clear_distance_fog` does: the air fog and the render-distance fog, while atmospheric, not blind, not in darkness and not under boss fog. The shader melts the world's far edge into the land and sky beyond, as on Horizon.
- **The frame:** the shader reads the game's own sky colour (the `SKY_COLOR` environment attribute) and fog colour, as Horizon's frame does.
- **`/skies`** is a client command, gated to operators, with completion.
- **Settings page** (`SkiesSettings`, the commands.rs labels and clicks; `client/SkiesScreen`):
  - Fabric has no Options > Mods page, so a "Big Skies..." button on vanilla's Options screen opens it.
  - Each of its seven buttons runs the command it stands for.
  - `SettingsCheck` tests it headlessly.
- **Iris** (`render/ShaderPacks`): while a shader pack is in use (`IrisApi.isShaderPackInUse`, read by reflection), the pass is off and vanilla's clouds, fog and rain are left alone.
- **Draw order:** the Big Skies pass runs first, inside `LevelRenderer.render`. Wilds' passes run after it, in `GameRenderer.renderLevel`. This is Horizon's order, agreed with the Wilds session.
- The real `BigSkiesApi` for Wilds.

## Evidence
- **`java\test.ps1`:** `verifyAll: all passed`, including `vanillaUnchanged` 24/24 and `:big-skies:headlessCheck` ALL OK (shaders, sim parity, land tests, settings buttons).
- **Client gametest** (`gradlew :big-skies:runClientGameTest`; Vulkan, RTX 3080, Sodium 0.9.4, no shader pack, 960x540). The screenshots are in `java/big-skies/docs/000*_sky_*.png` and the full results in `java/big-skies/docs/skies-gametest-results.txt`.

  | Scene | Overhead (`/skies status`) | GPU mean / p95 |
  |---|---|---|
  | clear | cloud 0% | 0.39 / 0.40 ms |
  | overcast (deck here) | cloud 94%, rain 12% | 1.71 / 2.12 ms |
  | rain (front here) | cloud 100%, rain 70%, vanilla raining | 1.80 / 2.25 ms |
  | storm (cell 6 km west, bolt) | growing thunderstorm 6 km west | 1.73 / 2.13 ms |
  | dusk | clear | 0.65 / 1.19 ms |
  | night (aurora) | clear, northern lights shown | 0.57 / 0.97 ms |
  | night, new moon (day 4) | the same sky four days on | 1.39 / 1.78 ms |

  - The CPU recording costs 0.04 to 0.08 ms a frame.
  - Console `/skies weather showery` reached the host's sky.
  - Options has the Big Skies button, and the page shows its seven labels.

- **Night clouds are lit as on Horizon.**
  - By night the moon lights the clouds at 0.012 of the sun's light, far brighter than a real moon on purpose, and the eye adapts up to 7×. These values are in `skies.wgsl` and match the GLSL, and the moon's phase is read the same way as in `lib.rs`.
  - Day 0 is vanilla's full moon, so the night scene shows moonlit grey clouds, as in Horizon's own `5-northern-lights.jpg`.
  - The new-moon scene (`0006_sky_night_new_moon.png`) shows the same clouds dark against the stars.
- The GPU times vary between runs by up to about 2× in the same scene (dusk was 0.65 ms, then 1.19 ms), so treat them as rough.

## Gaps
- **The rain scene** draws the deck under a fresh rain front as deep blue-grey. Horizon's `6-front-rain.jpg` is greyer.
  - The sim is bit-identical, the shader was reviewed line by line, and the frame's sun follows post.rs.
  - So this is probably Horizon's look for this setup: a flat world, a fresh front, and a morning sun 45° up.
  - It was not compared with Horizon itself (no off-game Horizon render of the shader exists). Worth one look in game.
- **The storm shot** shows a *growing* cell, still white. A mature, anvilled storm would need a longer wait in the test.
- **GPU cost:** Horizon's README gives about 2 ms at 1440p for the whole sky. Here it is 0.4 to 1.8 ms at 960x540. Per pixel that looks dearer, but the gametest's small window and very high frame rate are not a fair comparison. Measure at 1440p in game.
- **The Iris check is not run** (Iris is not approved to download). The lighting bridge to Iris (Q9) is left for after the release.
- **Not run** on OpenGL, AMD or Intel.

## Distant Horizons (branch `claude/java-skies-dh`, 2026-12-17)

Big Skies now works with Distant Horizons 3.4.1 (API 7.3.0). Without DH none of it loads.

**The fault it fixes.** DH draws its far land into its own depth target and copies only the colour into Minecraft's
picture. Minecraft's depth stays "sky" there, so the sky pass painted over all of DH's land (the first DH run showed
the far world almost black at noon).

**How.**
- `client/dh/DhCompat` (the only class that names DH's API) listens to `DhApiBeforeApplyShaderRenderEvent` and hands
  `render/DistantDepth` DH's depth target (DH 3.4 gives `[GpuTexture, GpuTextureView]`), its depth range and
  direction, its projection's depth row and its reach (chunk render distance × 16).
- DH's depth is decoded through the projection DH drew with (`d = b / (z + a)` from its row-major `m[2][2]`,
  `m[2][3]`). The event's own `nearClipPlane` (99) is not that projection's near plane (7.5): decoding with the
  event's planes read every DH distance about 10 times too far, which drowned the island in haze and pushed DH's
  land past the world's edge into the sky.
- On a frame DH drew, `SkyPass` runs one small pass, `skies_depth.fsh`: Minecraft's depth and DH's as distances, the
  nearer kept, written as reverse-Z over a far plane pushed out to DH's (`SkyPass.farther` re-solves the projection
  so the near plane keeps its depth). The two sky stages read that merged depth, and the far-edge fade uses DH's
  reach, so the haze builds with the real distance and clouds sort against DH's land.
- While Big Skies draws, DH's own fog and its far (vanilla) clouds are off by API override; the overrides are cleared
  when the sky stops, so the player's DH settings come back.
- `SkiesGlue` and `BigSkiesClient` only call `DhCompat` when the mod `distanthorizons` is loaded.
- Build: `clientCompileOnly distanthorizonsapi:7.3.0`; `-Pdh` adds Ranges and DH 3.4.1 to the gametest run only.
- A probe for the gametest (`DistantDepth.probeWanted`) reads the merged depth and DH's raw depth back to the CPU.

**Proof** (`gradlew :big-skies:runClientGameTest -Pdh`, Ranges seed 20261112, high over the `dh-on.png` island at
-192 230 -4600, DH 256 chunks; numbers in `java/big-skies/docs/dh-skies-results.txt`):
- distances: the sky pass's distance for 33 pixels held against a march over the generator's own surface heights
  (water included): every pixel with DH or Minecraft depth within 0.2–3% (e.g. 289.5 read for 289 true, 222.2 for
  224, 161.7 for 162);
- the pass used DH's depth on 13,624 of 13,816 DH frames (the rest come before DH's first draw);
- sky pass GPU at 1280×720: clear 1.5 ms, overcast 2.4 ms (the game runs at 30 fps with DH here);
- shots: `java/big-skies/docs/dh-sky-clear.png`, `dh-sky-overcast.png`, `dh-sky-overcast-opaque-water.png`,
  `dh-skies-off.png` (DH with Big Skies off, for comparison); each scene's weather status is in the results;
- headlessCheck: ALL OK, with `skies_depth` compiled both ways and the `farther` projection test;
- without DH: the normal six-sky gametest passes with the same numbers as before; `vanillaUnchanged` 24/24.

**Gaps.**
- **DH draws only about 380 blocks round the camera in this world.** DH's own raw depth is empty past that (land at
  600–2,500 blocks and the sea past the island alike), DH's share of the picture holds at 26% over 1,000 ticks of
  waiting, and with Big Skies off the same view shows vanilla's sky beyond the island (as Ranges' `dh-on.png` does).
  So the khaki band past the island is not DH's sea under the wrong haze: nothing is drawn there, and Big Skies shows
  its below-horizon sky, as it does past Minecraft's render distance without DH. Why DH stops at ~380 blocks here
  with 256 chunks set is a Ranges/DH question (Ranges' far generator or DH's LOD build), not Big Skies'.
- DH's see-through water writes no depth (and nothing beyond the ring draws at all), so the "DH coloured it but wrote
  no depth" case could not be tested; near the island DH's sea does have depth (its sea floor), read correctly.
- Far mountains under the haze were not shot, for the same reason.

## Past the world's edge (branch `claude/java-skies-edge`, 2026-12-17)

**The fault.** Past the drawn world, below the horizon, the half stage drew `far_ground`: a dim olive land lit by the
sun with little air in front. On Horizon the far terrain always covered it; on Java everyone flying high or standing
on a peak saw a flat khaki plane at the edge of their render distance (with or without Distant Horizons).

**The change** (`skies_half.fsh` only). `far_ground` is replaced by `distant_land`, and the air in front of it is
taken along a level ray in that direction:
- the far world sits where a sea-level plane would be in that direction, never nearer than the world's edge or 4 km
  (whatever is past the edge is seen from far);
- its colour is a dark blue-grey (sea and forest from far) lit by the sun and moon and, more than before, by the sky;
- the air between is the sky's own (`atmosphere` over that distance, 4 steps), and toward the horizon line it blends
  into the sky's full horizon colour, so the haze thickens to the horizon: blue-grey on a clear day, grey under a
  deck, amber-to-dusky at dusk, dark at night;
- the far-edge fade of the drawn world (0.8 to 0.97 of the render distance, or DH's reach) melts into the same colour,
  so Minecraft's square edge without DH is softened into it.

**Proof** (`runClientGameTest -Pdh`, high over the island at -192 230 -4600, clear, overcast, dusk and night, DH on
and off): `java/big-skies/docs/edge-grid.png` (left column DH on, right DH off; rows clear, overcast, dusk, night),
the single shots `edge-*.png`, numbers in `edge-results.txt`. Cost: the six-sky gametest's sky pass is unchanged
(clear 0.68 ms, overcast 1.54 ms at 960×540, against 0.62 and 1.66 before); the extra march runs only on pixels past
the edge, below the horizon. headlessCheck ALL OK.

**The far-edge fade, Java's own band.** The fade of the drawn world into the land beyond now runs over the last
tenth of the render distance (4 to 64 blocks), as vanilla's own fog does, instead of Horizon's 0.8 to 0.97 (which
blended into Horizon's far terrain): at a render distance of 10 the old band faded out everything past 128 blocks.

**With DH at its full reach** (Ranges' `claude/java-ranges-dhfar`, merged through `claude/java-port`): DH covers 57%
of the view, and the depth probe now holds DH's far land out to 2.5 km: all 33 pixels within 3% of the true distance
(2548 read for 2544, 930 for 932 on a slope at y 178). The far coast and mountains stand under the haze, paler with
distance; the far sea stays blue. Shots: `edge-grid.png` (left DH on, right DH off; rows clear, overcast, dusk,
night), `edge-dh-*.png`, `edge-nodh-*.png`; the whole pack's mountain views with this branch:
`edge-pack-ranges-mountain.png`, `edge-pack-vanilla-mountain.png`.

**The pack test's mountain views.** The "Valley fog 100%" in the pack's results is the status at the world's start
(time 0); the test then sets time 5000, when the fog has lifted completely (`Skies.fogNow`: gone by 0.15 of the day),
so valley fog plays no part in those shots. And valley fog is only marched between its own floor and top, so from a
summit the view looks down onto it, never through a wall of it. Past the Ranges summit's rim the skies-off shot shows
only sky between vanilla's clouds too: that land is beyond the render distance or below the picture. The vanilla
world's seed changes each run, so its mountain is a different place each time.

**Gaps.** The white banks lying on the sea and the island's lowlands in the DH shots are Big Skies' sea fog and mist
(cold, humid air over the sea), as Horizon has them; whether they should be that strong at noon is a weather call,
not an edge one. The valley fog on Ranges' land floors past the edge shows as faint streaks at night.

## The sky moves with the world under walking's view bob (RC1 and RC1b playtests, 2026-12-17)

**The fault.** RC1: "the sky clouds move when walking but not flying". The game multiplies walking's view bob (a
small nod and roll, and a dip of the eye of about 0.1 block) into the level's projection. `ray_dir` found each
pixel's direction from a point at depth 0.5 along it, which in reverse-Z with a near plane of 0.05 is only 0.1 block
from the eye: the bob's 0.1-block dip swung that direction by tens of degrees, so the sky leapt about far more than
the world. The first fix (1e29e62) took the bob off the sky altogether, which pinned the sky while the land nodded
in front of it: "as if the whole world is shaking up and down like an earthquake" (RC1b, with DH).

**The fix.** Every ray (the sky's, the celestial bodies', the haze's over the land, the rain's) is now the pixel's own
ray through the bobbed projection the world was drawn with: from its point on the near plane to its point on the far
plane (`sky_ray` in `skies_frame.glsl`; `ray_dir` uses it). So the sky turns with the world under the bob's nod and
roll, as vanilla's sky does, and the bob's dip moves it by nothing, as anything at infinity. The world's points are
found through the same projection as before. DH reads the same bobbed matrix (its `ProjectionMatrixBuffer` hook sees
what the game passes, our test bob included), so its far land nods with the near land; the depth merge uses DH's own
depth row and the bobbed projection, as the near land. The extra sky matrix of 1e29e62 is gone.

**Proof** (`BobCheck`, in the six-sky gametest and the DH gametest). A still frame, a 2-degree nod, a 0.1-block dip and
a still frame again, held in the level's projection where the game puts its own bob; for each band of the picture,
the vertical shift that best matches it, to a tenth of a pixel, with the clouds' own drift between the still frames
taken off. The nod should move each band as the camera's turn moves that row (worked out from the projection); the
dip should not move what is far off. Six-sky gametest, under the overcast deck (focal 339 px):

| band | nod (camera's turn) | dip |
|---|---|---|
| sky, cloud deck | -14.74 (-14.39) | -0.15 |
| horizon, sky over ground | -12.07 (-12.10) | 0.29 |
| wall 40 blocks off | -11.98 (-11.95) | 0.98 |

The DH gametest, from y 230 over the island under the overcast (focal 373 px; DH on, then off):

| band | DH on: nod (camera's turn) | dip | DH off: nod | dip |
|---|---|---|---|---|
| sky, the cloud deck's edge | -15.14 (-15.34) | -0.01 | -15.01 | 0.00 |
| far ridge against the sky (DH's land, hazed) | -13.06 (-13.31) | -0.23 | -13.20 | 0.00 |
| far coast and sea | -12.55 (-13.08) | -0.11 | -13.08 | 0.00 |
| near land | -18.79 (-19.72) | 0.05 | -19.22 | 0.10 |

(With DH on, the land's own drift between the still frames is about half a pixel: DH refining its far land.) The
depth probe still holds (33 pixels within 3% to 2.5 km), and `test.ps1` passes (`vanillaUnchanged` 24/24).

With RC1's ray put back for one run, the sky jumps 45.07 px under the dip while the wall moves 1.06. (1e29e62's
pinned sky would show 0 under the nod against the land's 12.)

**`Requested post effect does not exist: minecraft:end_of_frame`** in RC1's log is vanilla's own: 26.4's
`GameRenderer` adds the fixed `END_OF_FRAME_POST_EFFECT` (`minecraft:end_of_frame`) to its requested post effects,
and 26.4 ships no such effect; none of the pack's mods names it.

## The light line along DH's far land at night (RC3 playtest, 2026-12-18)

James saw a flickering blue-white outline along the top of DH's distant land at night (`rc3-night-dh-outline.webp`).

**What it was.** The tops of DH's coarsest far LOD columns. Moonlit tops are lighter than their sides, and they end
crisp against the dark sky as 1-pixel dashes that flicker with any movement. DH's own fog normally melts that far
land away. Big Skies turns DH's fog off while it draws its own haze, but its far-edge fade covered only the last
64 blocks of DH's reach (1.6% at 256 chunks). With the sky off, DH's fog hides that land completely.

**The fix.**
- `skies_half.fsh` / `SkyPass.java`: over DH's land the far-edge fade now runs over the last quarter of DH's reach,
  into the land and sky beyond. The length is passed in `FrameCameraRest.w`. Without DH it is vanilla's last tenth
  (4 to 64 blocks), as before.
- `skies_join.fsh`: the 3x3 upsample now gives land pixels only land texels, and sky pixels only sky texels,
  unless none of their own kind is near. The sky's distance is infinite in the half-size texture, so a sky pixel
  weighed the land texels beside it the same as the sky's and took on the land's haze.

**Proof** (DH gametest, `DhSkyGameTest.edges` and the 2560x1080 `night_wide` shot):

| | Before | After |
|---|---|---|
| Far-coast columns, 2560x1080 night, x 150-800 y 470-530, with a pixel lighter than 3 px above and below by >12 | 238 of 650, land dashes e.g. (73,71,90) on sky (27,31,53) | 224 of 650, all of them the sea's own wave sparkle under the horizon; no land left there (it melts into the haze). By >20: 82, all sea |
| Day silhouette, 854x480 over 6 frames: lighter than land and sky by >12, on the edge / just above it | 24 / 96 | 21 / 1 |
| Night silhouette (the snowy far ridge), on the edge | 193 | 162 (DH's speckled moonlit snow; 189 with the sky off) |

- The view-bob check holds with DH on and off.
- The 33-pixel depth check holds (failed: false).

**Gaps.**
- The 854x480 night edge count stays at DH's own level, set by the snow ridge's texture.
- Far DH land past three quarters of its reach is now hazier than before.
- Wilds' near-to-DH water fade (417cdec) is Wilds' own pass and is untouched by this. It wasn't loaded in this
  gametest, so the two together are unchecked off-game.
