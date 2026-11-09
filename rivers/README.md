# Horizon Rivers

Rivers that run, in every world: Ranges, vanilla and Continents.

Minecraft's water is level. The mod knows which way each river runs, and while you are at the water's surface,
swimming or in a boat, it pushes you downstream. A boat reaches the river's speed in a few seconds; you can paddle
against the current, slowly. Lakes and the sea are still. The rivers' water is drawn running, too: within about 250
blocks of you a river's surface shows vanilla's flowing water texture heading downstream, and with Aurora its waves
drift with the current.

- **Ranges and vanilla worlds:** a river runs toward the sea. Vanilla's rivers are level with the sea, so the mod
  works it out from the biomes around you: it maps how far each place is from the sea by water (along rivers, which
  is quicker than over land) 8 km round you, and turns each river downhill on that map, along its banks. About 1.5
  blocks a second mid-stream, slower near the banks, and barely moving where a river runs along the coast rather
  than toward it. With no sea within 8 km a river is still.
- **Continents worlds** (`terrain=continents`, see `ranges/continents/README.md`): the map behind the world knows
  which way each river runs and how fast: about 2 blocks a second on the big lowland rivers, up to 4 in the
  mountains, a little slower near the banks. You can't float up a fall.

```
/rivers                 the current where you are, and how far the sea is by river
/rivers off | on        turn it off or on until the next start
/rivers strength 2      twice the river's speed (0 to 3)
```

Turn it off with `rivers=off` in `settings.txt`, or `play.cmd norivers` for one start.

How it works: in Continents worlds engine patch 0015 gives each river's current as the world's density functions
`horizon:continents/current_x` and `current_z` (blocks a second), which the mod reads with `world.read-density`.
Elsewhere the mod reads the biomes round you at sea level with `world.read-climate` (the world's generator answers
for places not yet generated too): 127 by 127 cells 128 blocks apart for the sea far off, the same 16 blocks apart
for the last kilometre, and 64 by 64 cells 8 blocks apart round you for the rivers themselves. A river cell's
direction comes from the shape of the river round it (the slope of its banks, turned a quarter) and its sense from
which way the sea is nearer by water (`mod/src/seaward.rs`). While your feet are within a couple of blocks of the
surface it adds the current to your speed with `world.push-player` (patch 0013 makes that push the boat you ride).
The current round you goes to the game with `render.set-water-flow` (engine patch 0027), which draws still water's
tops where it runs as flowing water, turned per block like vanilla's flowing water.

`python rivers/tools/build.py` builds `dist/rivers` (`tools\build.cmd` does it with the rest).

## On plain Horizon (native build)

`python rivers/tools/build_native.py` builds `rivers/dist/rivers.hnmod`, a native mod for upstream Horizon (the
Nightly that Skies' native build pins), with the mod's code unchanged (glue in `rivers/native`). There the current
carries boats and swimmers toward the sea as above, and the rivers are drawn running by the game's own water renderer,
with or without a shader: where a river runs, a still water source's neighbours downstream look a little lower to the
fluid mesher's flow (vanilla's `FlowingFluid.getFlow`), so it draws the top with the flowing sprite heading downstream
(`rivers/native/flow.rs`, two mixins on the mesher; the water's shape and physics stay vanilla's). Continents worlds
are the fork's, so on plain Horizon every world's rivers are found by the sea.

The native mod has the id `rivers`, as the WebAssembly one has: `mod.rivers:false` in `horizon-mods.txt` turns
either off.
