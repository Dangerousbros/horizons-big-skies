# Hydrology 1.0.0 for Minecraft Java 26.4 (Fabric)

The three Hydrology mods, Ranges, Big Skies and Horizon Wilds, ported from Horizon to Minecraft Java Edition
26.4 on Fabric. They add no blocks, items or mobs and make no gameplay changes. Every mod works on its own, and
they are made to work together.

| Mod | What it does | Side |
|---|---|---|
| **Ranges** (`ranges-1.0.0+mc26.4.jar`) | Terrain for new worlds: continents in open sea, long mountain ranges, rivers that run from source to sea, coasts and islands, special cave regions and underground rivers. Choose the **Ranges** world type when you create a world. | Server and client |
| **Big Skies** (`big_skies-1.0.0+mc26.4.jar`) | Weather as a place on the map: storms you watch arrive, fronts and showers, a physical sky with volumetric clouds, valley fog and the northern lights. | Client, plus a server half for the weather |
| **Horizon Wilds** (`wilds-1.0.0+mc26.4.jar`) | Ambience: wind in plants and leaves, living water with waves and flowing rivers, layered sound with echo, and beach finds. No shader pack needed. | Client |

## Requirements

- Minecraft Java **26.4**, Fabric Loader **0.20.1** or later, **Fabric API**, Java **25**.
- **Sodium 0.9.4** is recommended. Wilds' wind is drawn through Sodium's terrain shader.
- **Distant Horizons 3.4.1** is optional and supported. Ranges feeds DH's far terrain from its own map, Big Skies
  draws its haze over DH's land, and Wilds gives DH's far water the same look as the near water.
- No shader pack is needed. Iris is untested.

## Where the Java version differs from Horizon 1.0

From now on the Java version is the main one, and these changes were made here first.

**Ranges**

- Mountain summits read as natural ground (scree, frost-split rock and snow) instead of noise.
- Vanilla's caves inside each special cave region take on that region's rock and palette. Vanilla's giant caves
  are thinned in the desert caves and the karst.
- Underground rivers are twice as common. Sinkholes and passages always reach river water, and about half the
  rivers run at y 14–36, where you meet them in ordinary caves.
- `/ranges locate <kind>` finds river, sinkhole, rift, heart, lava_tube, karst, sea_cave, hall, volcano,
  volcanic_island, geothermal, geyser, hot_spring, salt_lake, waterfall, glacier, summit and arch. The vanilla
  `/locate biome` works for the cave biomes too.
- A final pass keeps plants from floating over caves.

**Big Skies**

- The sky moves with the world when your view bobs, as in vanilla.
- With Distant Horizons, the furthest land melts into the haze instead of ending in a hard line.

**Horizon Wilds**

- River flow is easier to read, and small streams show flow lines along the current.
- Desert and oasis caves are dry, with no dripping sounds.
- A cave pool has one look over its whole surface, even under a shaft open to the sky.
- Desert and savannah shrubs darken at night like the ground around them.
- With Distant Horizons, far water takes Wilds' look, so there is no seam where the near water ends.

## Known limits

- Ranges only changes worlds made with the Ranges world type. Other worlds are untouched; the pack's tests check
  that a vanilla world's chunks come out identical.
- Tested on NVIDIA under Vulkan. AMD and Intel graphics, Iris, and multiplayer servers are untested.
- Distant Horizons recommends a concurrent garbage collector. Add `-XX:+UseZGC` to the game's Java arguments for
  smoother frames.

## Licence

MIT. Sounds in Horizon Wilds are CC0 recordings; see `java/wilds/src/main/resources/NOTICE-sounds.md`.
