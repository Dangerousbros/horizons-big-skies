# Notices

- **Horizon** (`bin/`, built locally): Horizon by Ludovic, MIT License, built from Stink-O's mod-API fork
  (https://github.com/Stink-O/horizon, branch `mod-api-input-ui-render-world`). `tools/build.cmd` copies the
  fork's license and third-party notices into `bin/` (`LICENSE-horizon.txt`, `THIRD_PARTY_NOTICES-horizon.md`).
- **Engine patches** (`engine/patches`): changes to Horizon, under Horizon's MIT License.
- **Horizon Skies** (`skies/`): Copyright (c) 2026 James Vickers, MIT License. Original code; the published
  techniques it implements are credited in `skies/NOTICE`. Its native build (`skies/native/`) adapts Orbital
  Laser's native glue, SDK and post pass (https://github.com/Stink-O/orbital-laser, MIT License, Copyright (c)
  Stink-O); the license text is in `skies/NOTICE`.
- **Horizon Rivers** (`rivers/`): Copyright (c) 2026 James Vickers, MIT License. Original code.
- **Horizon Ranges** (`ranges/`): original, MIT License. It builds its preset from the vanilla worldgen the Horizon
  launcher prepared from your own copy of Minecraft, so no Mojang data is included here.
- **Aurora** (engine patches 0016 to 0021): the game's own shader, original code under Horizon's MIT License. No
  code from Complementary or other shader packs is used. It implements published techniques: cascaded shadow maps
  with Poisson-disc filtering, screen-space reflections, Schlick's Fresnel approximation, screen-space light shafts
  (Mitchell, GPU Gems 3), a dual-filter bloom with Karis's brightness-weighted average (Jimenez, "Next Generation
  Post Processing in Call of Duty: Advanced Warfare") and interleaved gradient noise (Jimenez). An earlier Aurora, a
  shader pack written with ChatGPT (Codex), was replaced by it.

Horizon Skies, Rivers, Ranges, Aurora, the engine patches and the tooling were written with Claude (Anthropic).

Horizon is unofficial and not affiliated with Mojang or Microsoft; playing needs your own copy of Minecraft: Java
Edition. Minecraft is a trademark of Mojang Synergies AB.
