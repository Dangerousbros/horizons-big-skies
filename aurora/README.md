# Aurora Skies compatibility edition

This is the loadable compatibility edition for the installed horizon-orbital
fork. It uses that fork's GLSL-to-wgpu pack loader. Its native WGSL API crate is
not wired into the running game; the earlier .hshader compatibility artifact
was validator-only and must not be used here.

Two passes add bloom, gentle colour grading and spatial edge antialiasing after
Skies. They do not replace Skies' clouds, fog, precipitation or weather simulation.
Without Skies, they process the vanilla world instead. These are finishing
effects, not the advanced native pack's shadows and reflective materials.

This fork selects packs through HORIZON_SHADER_PACK, not a native pack menu.
Use the provided test launcher or set HORIZON_SHADER_PACK to this extracted
folder's absolute path before launching Skies. The loader also supports ZIPs.

## In Horizons: Big Skies

`play.cmd` sets HORIZON_SHADER_PACK to this folder when `aurora=on` in
`settings.txt`. This is a copy: the source project, with build and test tools
and the fuller native pack, is ChatGPT's (Codex) workspace in
`Documents\Codex\2026-11-03\id-like-you-to-build-a` (`pack-skies-legacy/`).
