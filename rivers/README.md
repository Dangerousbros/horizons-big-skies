# Horizon Rivers

The current of a Continents world's rivers (`terrain=continents`, see `ranges/continents/README.md`).

Minecraft's water is level, so a Continents river is a chain of still pools, each a block or more below the one
upstream. The map behind the world knows which way each river runs and how fast: about 2 blocks a second on the big
lowland rivers, up to 4 in the mountains, a little slower near the banks. While you are at the water's surface,
swimming or in a boat, the mod pushes you downstream at that speed. A boat reaches the river's speed in a few
seconds; you can paddle against the current, slowly, but you can't float up a fall. Lakes and the sea are still.

```
/rivers                 the current where you are
/rivers off | on        turn it off or on until the next start
/rivers strength 2      twice the map's speed (0 to 3)
```

Turn it off with `rivers=off` in `settings.txt`, or `play.cmd norivers` for one start.

How it works: engine patch 0015 adds each river's current to the map, as the world's density functions
`horizon:continents/current_x` and `current_z` (blocks a second), and `world.read-density`, which lets a mod read a
world's own density functions. A few times a second the mod reads the current and the water level at your column,
and while your feet are within a couple of blocks of the surface it adds the current to your speed with
`world.push-player` (patch 0013 makes that push the boat you ride). In a world without the map it reads nothing back
and does nothing.

`python rivers/tools/build.py` builds `dist/rivers` (`tools\build.cmd` does it with the rest).
