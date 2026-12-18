> **A record from the feasibility proof** (`Horizons/java-proof/wilds-java`, 2026-12-16), kept as it was. Since the
> move into `java/wilds` the commands are `.\java\gradlew.bat -p java :wilds:build` (headless check included) and
> `:wilds:runClientGameTest` (opens a game window); outputs are under `java/wilds/build/`.

# Wilds on Java: wind in plants under Sodium, without a shader pack

Minecraft 26.4, Fabric Loader 0.20.1, Fabric API 0.169.4+26.4, Sodium mc26.4-0.9.4-fabric, Java 25.

**Status:** it builds against the real Sodium 0.9.4, the headless check passes, and **the client gametest passes
in the real game**: the plants sway on screen under Sodium's own terrain shader, on the Vulkan backend (RTX 3080),
with no shader pack. See "The first run in game" below.

## Commands

From a PowerShell in `java-proof` (the env script sets JAVA_HOME and the Gradle home for that process only):

```powershell
. "C:\Users\James Vickers\Desktop\Projects\Horizons\java-proof\env.ps1"
& "$r\fabric-base\gradlew.bat" -p "$r\wilds-java" build --console=plain       # compile + headless check (no window)
& "$r\fabric-base\gradlew.bat" -p "$r\wilds-java" runClientGameTest --console=plain   # OPENS A GAME WINDOW
& "$r\fabric-base\gradlew.bat" -p "$r\wilds-java" --stop
```

- **Headless report:** `wilds-java/build/headless/report.txt`.
- **Gametest output:** the screenshots and `wind-results.txt` land in `wilds-java/build/run/clientGameTest/screenshots/`.
- **In game:** use the client command `/wilds wind <degrees> <strength 0-1>`.
  - `/wilds wind weather` hands the wind back to the game's weather.
  - `/wilds wind off` and `/wilds wind on` switch the sway.
  - `/wilds wind status` says whether the shader patch took.

## The first run in game (2026-12-16)

### What was wrong

The first runs showed no motion at all: 0.00% to 0.13% of pixels changed between frames, and the gale screenshot
was the same as the wind-off one. The shader patch, the include patch and the compat check all reported success.

**The cause:** Wilds' uniforms never reached the GPU. Sodium's `GlobalUniforms.write` ends with
`Std140Builder.get()`, and `get()` **flips** the buffer. When Wilds' mixin ran after it, the buffer's limit was
200, the bytes Sodium had written. `WildsUniforms.write` checked `limit < start + 256` and quietly returned on
every frame, so bytes 208-255 of the slot stayed zero. The shader then read an enabled flag of 0 and moved nothing.

**The fix** (`WildsUniforms.java`): check the buffer's **capacity**, not its limit. The mapped view covers the whole
256-byte slot, so write past the limit through a cleared duplicate. If the slot is ever too small, Wilds logs a
warning once instead of failing silently. The headless check now runs Sodium's real `GlobalUniforms.write` on a
256-byte buffer, then Wilds' writer, and reads the values back. It reports "limit 200, capacity 256", which is the
case that broke.

### How it was found

A debug mode (`-Dwilds.debug=1`, or `gradlew runClientGameTest -PwildsDebug=1`; **off by default**). It lifts
every tagged plant vertex by half a block, whatever the uniforms say, and tints all terrain:
- red: the vertex carries plant bits;
- green: the enabled flag reached the shader;
- blue: the wind strength.

The debug run showed red plants floating half a block up, with no green or blue anywhere. So the material bits
arrive, and the patched shader is the one drawing them on Vulkan, in every pass. Only the uniforms were missing.
Sodium's mapped slot is 256 bytes (`DynamicGpuDataStorageMapped(label, 256, usage 136, 8)`; that usage is not the
uniform flag 128, so the block size is not rounded), so the gap had to be in Wilds' writer.

The other suspects were all ruled out:
- the tags were not masked (red in debug);
- the shader was not the wrong program or backend: the patch is used on Vulkan, in every pass, because Sodium
  builds all its pass variants from the one `sodium:blocks/block_layer_opaque` source;
- `equals` caching was not to blame: the mixin forces a fresh slot each frame.

### The numbers (gametest, Vulkan, NVIDIA RTX 3080, driver 610.88, 960x540)

| Check | Result |
|---|---|
| changed pixels, wind on, t0 vs t3 ticks | 13.70% |
| changed pixels, wind on, t3 vs t6 | 12.80% |
| changed pixels, wind off, t0 vs t3 | 0.00% |
| changed pixels, wind on vs off | 24.10% |
| frame time, wind off / on / off / on | mean 16.1 / 15.8 / 15.6 / 16.3 ms; p95 about 50.6 ms each |

- **Frame times:** the gametest steps frames in lockstep with ticks, so these say "no measurable cost", not how
  fast the game runs.
- **Leaning the right way:** in the gale, the poppy's petals moved 10 px downwind (toward -x, right on screen).
  Its base leaves stayed within 1 px.

### Screenshots (`docs/`)

- `wind_off.png`, `wind_gale.png`: the same view with the wind off, and in a full gale.
- `wind_on_t0.png`, `wind_on_t3.png`: two frames 3 ticks apart at strength 0.6.
- `diff_wind_on_t0_vs_t3.png`: the pixels that moved between those two frames, in red over the darkened frame.
  The grass, flowers, wheat and leaf hedge all move; the ground does not.
- `diff_wind_off_vs_gale.png`: the same, off against the gale.
- `crop_flowers_off_vs_gale.png`, `crop_sunflower_off_vs_gale.png`: 3x and 4x crops, off on the left and gale on
  the right.
  - The flowers lean downwind with their feet in place.
  - The sunflower's two halves lean together, with no gap at the join.
- `crop_hedge_off_over_gale.png`: the leaf hedge, off above and gale below. No sky shows through it.

### What still looks weak

- **Seen only at gametest size:** 960x540, from one camera, and only on Vulkan with NVIDIA.
  - The OpenGL backend and AMD/Intel drivers have not run it.
- **Leaf gaps against logs:** not checked. The hedge has no logs.
- **Not tested:** the 1024-block camera wrap, and the hourly clock wrap.
- **The gale lean is strong.** At strength 1.0 the flower heads move about a third of a block. That is by design
  (the cap is 0.62 blocks per block of height), but James may want it softer.

## The approach chosen: tag at mesh build, move in Sodium's vertex shader

There were two candidates.

**A. Shift vertices when Sodium builds the chunk mesh.** This is what Flora Physics and Windblown do.
- **No smooth motion.** A mesh is built once and reused. To animate, chunks must be rebuilt again and again, which
  costs a lot and makes the motion step, or the plants get a fixed lean that never moves.
- **Deep hooks.** It hooks deep inside Sodium's mesher: the quad pipeline, vertex arrays and the encoder. That is
  the code Sodium rewrites most (0.6, 0.8 and 0.9 each changed it). That is why these mods break between versions.

**B. Move the vertices in Sodium's terrain vertex shader. This is the one chosen.**
- **How it works:**
  - The GPU moves every plant vertex every frame from a few uniforms (wind direction, strength, gust clock).
  - The mesh is built once and never rebuilt for the wind. The motion is smooth at any frame rate.
  - Turning it off is a uniform, with no rebuild.
  - This is the same thing shader packs do, but inside Sodium's own shader, so it is **not a shader pack**.
- **The one thing the shader can't know is which vertices belong to plants.** Sodium's vertex has no block id.
  - **Kind of plant:** a hook in the mesher writes it into the quad's material byte. Sodium uses only bits 0-2 of
    that byte. Bits 3-5 hold the kind and bits 6-7 the stiffness, and they reach the shader as `_material_params`.
  - **Foot or top:** read from the texture, with no extra data. Sodium already stores, for each vertex, whether its
    v is above or below the quad's mean. A plant sprite has its top at low v, so that bit tells the top from the foot.

B is chosen because:
- it is the only one that gives smooth wind without rebuilding chunks;
- its hooks are small and sit on Sodium's most stable surfaces.

Its biggest dependencies are on vanilla code, not Sodium's:
- **Shader text:** in 26.x, Sodium loads its shaders through the game's own `ShaderManager` and resource system.
  Wilds patches the text there, in a vanilla class.
- **Patching method:** the text is patched with anchored find-and-insert, not shipped as a replacement file.
  - Any Sodium change elsewhere in the shader carries through.
  - A missing anchor leaves the shader untouched, logs why and turns the wind off. It never gives a broken shader.

### What it does

- **What sways:**
  - short grass, ferns, flowers, saplings, dry grass and bushes;
  - crops (wheat, carrots and the like, and stems);
  - two-block plants: tall grass, large fern, sunflower, lilac, rose bush and peony. The two halves stay joined at
    the middle;
  - leaves: the whole block trembles slightly, more in gusts. The motion depends only on position, so corners shared
    by leaf blocks move together and no cracks open.
- **Roots stay fixed:** a plant's foot never moves, and its top leans downwind.
- **The motion:** Wilds' own maths (`flora.wgsl`, `wind.rs`), ported line for line:
  - a mean lean that grows with strength;
  - gusts that travel downwind as patches at the wind's speed;
  - a sway about the lean and a flutter that quickens with the wind;
  - a faint idle sway in still air;
  - the lean is capped at 0.62 blocks for each block of height.
- **Inputs:** a direction and a strength (`horizons.wilds.Wind.set(degrees, strength)`, `clear()`, `setEnabled()`).
  - A server packet or Big Skies' weather would call those.
  - Without them, the game's weather sets the wind, the way Wilds does: light air when clear, a breeze in rain, a
    gale in a thunderstorm.

### Files

| File | What |
|---|---|
| `src/main/resources/assets/wilds/shaders/include/wind.glsl` | The sway, in GLSL. A normal shader include, so a resource pack can override it. |
| `src/main/java/horizons/wilds/ShaderPatcher.java` | Anchored text patches for Sodium's `globals.glsl` and `block_layer_opaque.vsh`. |
| `src/main/java/horizons/wilds/WindMath.java` | The same maths in Java, for the tests. |
| `src/main/java/horizons/wilds/Wind.java` | Wind state, clocks and the public API. |
| `src/client/java/horizons/wilds/client/PlantKinds.java` | Block to plant-kind bits. Vanilla block classes only. |
| `src/client/java/horizons/wilds/client/Compat.java`, `mixin/WildsMixinPlugin.java` | Sodium version gate and patch state. |
| `src/client/java/horizons/wilds/client/mixin/*.java` | 2 vanilla mixins and 3 Sodium mixins (below). |
| `src/headless/java/...` | The headless check. |
| `src/gametest/java/.../WindInPlantsGameTest.java` | The client gametest (passes; waits on Sodium's `isTerrainRenderComplete()`, because Fabric's `waitForChunksRender` watches vanilla's chunk renderer and times out under Sodium). |

## What it depends on (the dependency surface)

**Sodium 0.9.4 internals.** Each item below was checked by the headless check against the bytecode of the Sodium
jar. I also read the source at GitHub tag `mc26.4-0.9.4`, which matches.

| Sodium item | Used for | Kind |
|---|---|---|
| `BlockRenderer.bufferQuad(MutableQuadViewImpl, float[], Material)` and its single call to `Material.bits()` | OR the plant bits into the material byte | mixin `@ModifyExpressionValue` |
| `AbstractBlockRenderContext.state` (protected field), set in `BlockRenderer.renderModel` | which block is being meshed | field read |
| `MaterialParameters` uses bits 0-2 only; `CompactChunkVertex.packLightAndData` keeps the whole byte; `a_LightAndData` is `RGBA8_UINT` | the bits reach the GPU | assumption, checked |
| `UniformBufferManager.update(ChunkRenderMatrices, FogParameters, CameraTransform)` | per-frame clock, camera position | mixin `@Inject` HEAD |
| `UniformBufferManager$GlobalUniforms.write(ByteBuffer)` and `.equals(Object)` (a record) | write 3 vec4s at bytes 208-255 of Sodium's uniform slot; stop the slot from being reused while the wind moves | mixin `@Inject` |
| `GLOBAL_UNIFORM_SIZE = 256`; Sodium writes 200 bytes | room for Wilds' 48 bytes | assumption, checked |
| shader `sodium:blocks/block_layer_opaque.vsh`: `void main()`, the single `vec3 position = ...;`, `#include <sodium:globals.glsl>` and `<sodium:chunk_vertex.glsl>` | anchors for the patch | text anchors |
| `sodium:globals.glsl`: `uniform u_Globals { ... };` | add 3 vec4 members at the end | text anchor |
| `sodium:chunk_vertex.glsl`: `_material_params`, `_vert_tex_diffuse_coord_bias` | read by wind.glsl | names, checked at load |

**Vanilla 26.4.** These are stable as far as vanilla is.
- `ShaderManager$Configs.getShader(Identifier, ShaderType)`: the vertex shader text.
- `ShaderSource$CachedIncludeSource.create(Identifier, String)`: the include text.

## How likely it is to break, and the upkeep

- **Most fragile: the material bits.** If Sodium starts using bits 3-7, or changes the vertex format, the bits clash.
  - The headless check catches it: it reads `MaterialParameters` and `packLightAndData`.
- **The uniform slot.** Sodium could add uniforms past byte 208, or shrink the 256-byte slot. Both are caught.
  - The fallback: a small uniform buffer of Wilds' own. That means one more mixin where Sodium binds its uniforms.
- **The anchors.** Sodium could move or rename the mixin targets or the shader anchors. Both are caught. The
  vertex-shader anchor (`vec3 position = ...`) has survived every 0.9.x shader I looked at.
- **What a user sees if it breaks:**
  - The mod only wires in for the Sodium versions it was checked with (`>=0.9.4 <0.9.5`, in `Compat.java`).
  - Any other Sodium gets "wind in plants is off" in the log, and an unchanged game.
  - With a checked version, a missing shader anchor also turns the wind off. It never gives a broken shader.
- **Upkeep for each Sodium release:**
  1. Bump `sodium_version`.
  2. Run `gradlew build`. The headless check points at exactly what moved.
  3. Fix it.
  4. Widen `CHECKED_SODIUM`.
- **Expected effort:**
  - Most releases: minutes. Probably none of the five hooks move in a patch release.
  - A Sodium major rewrite of meshing or uniforms (as 0.6 and 0.9 were): a day or two.
  - That is much less than the mesh-time approach, whose hooks sit in the code Sodium rewrites most.
- **Minecraft updates** add the usual Fabric port work. The 26.x renderer (renderpearl) is new and still moving.

## What Iris (shader packs) does to it

- **Iris with no pack active:** Sodium's own terrain shader is used, so the wind should work. This is unverified:
  Iris was not installed, by the rule against downloading other mods.
- **With a pack active:** Iris compiles the pack's terrain programs in place of Sodium's. Wilds' patch is not in
  them, so the vanilla plants don't sway from Wilds. Most packs wave plants themselves.
  - The material bits still go into the mesh, and a pack ignores them.
  - Iris uses its own vertex format when a pack is on. Whether the `bufferQuad` hook and the bits are harmless
    there must be checked once Iris can be tried.
  - The gate is easy to extend: turn the hooks off when Iris reports a pack in use.
- **Matching Horizon:** this is the same split as Wilds on Horizon, where a pack's `[vertex]` stage owns terrain
  vertices. A Java Wilds could publish the wind to packs as Horizon Wilds does (`frame.mods[4]`), for example through
  Iris's custom-uniform hooks.
- **Without Sodium:** vanilla's own chunk renderer is not patched, so the plants stand still. Patching vanilla's
  `terrain` shader the same way would be the next step, if wanted.

## How the other Wilds visuals would map to Java

- **Water surface waves:**
  - **Wave motion:** use the same tool. Sodium meshes water through `ChunkVertexConsumer` with a material too, so
    water quads can be tagged and moved by the same patched vertex shader. Their colour comes from the fragment
    shader, also Sodium's and patchable the same way.
  - **The water look:** reflections, the glitter path, foam and the far-water map need a full-screen pass that reads
    the depth and colour of the picture. Wilds already draws its water look itself after the world on Horizon. On
    Java that becomes a custom render pipeline at Fabric's world-render events, or vanilla's post-effect chains (now
    renderpearl `PostChain`s).
  - **Size:** that is the biggest port, a renderer feature not a hook, but it uses vanilla APIs, not Sodium's.
- **Motes and particles** (pollen, fireflies, leaves, spray): the easiest part and the most stable.
  - Java has a proper client particle engine: custom particle types, providers and sprites, with vanilla sprites or
    a resource pack's.
  - It needs no Sodium hooks: Sodium only speeds up particle drawing through its public vertex API.
  - Falling leaves can read the same `Wind` state, so gusts strip trees in step with the swaying.
- **Sounds:** straightforward. Java plays custom `SoundEvent`s from the mod's own resources (OGG, so the CC0
  recordings would be converted), and `TickableSoundInstance` loops whose volume and pitch follow the place.
  - Cave echo needs OpenAL effects (EFX reverb). LWJGL OpenAL is there; mods such as Sound Physics do this.
- **The drawn undergrowth** on bare ground: on Java, the game's own grass now sways, so much of its job is done.
  Extra drawn tufts would be a custom render pass, as on Horizon.

## Judgement

**Can Wilds' look be done on Java without sacrificing it?**
- **Wind in plants:** yes, and better than on Horizon. Horizon Wilds can't move the game's own plants. On Java under
  Sodium, the real grass, flowers, crops and leaves sway with Wilds' own gust model, with no shader pack. This rests
  on five small hooks and two text anchors, all checked automatically.
- **Motes and sounds:** port cleanly on stable vanilla and Fabric APIs.
- **The water look:** the costly part. It is a rendering feature to rebuild on Java's new renderer, not something
  Sodium blocks.

**At what ongoing cost?**
- A check-and-bump for each Sodium release, kept cheap by the headless check that names what moved, plus normal
  Minecraft porting.
- Shader packs: Wilds steps aside for the pack, as it does on Horizon.
- The real risk is not the technique but that Sodium 0.9's renderer and Mojang's renderpearl are new and still
  changing. Expect bigger fixes at Sodium minor versions (0.10 and later) than at patch releases.

**Checked in the gametest:** rooted plants lean downwind, and the "wind off" frames are identical. The frame-time
comparison is rough. "Off" still runs the patched shader's early exit, and the gametest steps frames
in lockstep with ticks. A true baseline would be a run without the mod.

## What is not verified

- **Seen on screen in the gametest only** (see above), not in a played game. Still to confirm:
  - The top-or-foot test from the texture bit holds for every plant model. In the gametest it holds for the
    flowers, grass, wheat and sunflower.
  - The leaf tremble doesn't open visible gaps against logs.
  - The camera wrap: the place noise jumps once when the camera crosses a multiple of 1024 blocks, as Horizon Wilds'
    does.
  - The clock wraps hourly: plants re-phase once an hour.
- **The OpenGL backend:** the shader compiles to SPIR-V the way both backends consume it, but only Vulkan ran it.
- **Not tested:** Iris, Distant Horizons LODs (they won't sway) and other Sodium add-ons.
- **Plant classification is by vanilla block class.** Modded plants (none in this pack) would need a tag.
