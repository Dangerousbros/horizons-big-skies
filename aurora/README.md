# Aurora (Skies edition)

A light finishing shader for Horizons: Big Skies, in two passes:

- `composite`: a soft glow around bright areas (sun, snow, cloud tops) and a gentle saturation lift;
- `final`: directional edge smoothing.

It runs after the Skies post pass and reads only the finished colour picture (no depth), so it leaves Skies' sky,
clouds, fog and rain alone and works the same over smooth or blocky far terrain. Without Skies it processes the
vanilla picture.

The engine loads GLSL packs (`shaders/*.fsh`, `*.vsh`, `shaders.properties`) named by the `HORIZON_SHADER_PACK`
environment variable; there is no in-game pack menu yet. `play.cmd` sets it to this folder when `aurora=on` in
`settings.txt`. Engine patch 0004 is what lets a pack see the picture a mod drew.

Made with ChatGPT (Codex). This folder is a copy of the Skies edition (`pack-skies-legacy/`) from that project,
which stays its source and also holds a fuller pack (shadows, reflections, wet surfaces) for newer Horizon builds.
