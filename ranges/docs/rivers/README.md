# River valleys and waterfalls (seed 20261112)

Rendered by the preview crate without the game: `sh ranges/docs/rivers/render.sh before|after` from the repo root.
The `before-` images are the generator at `d44f767`; the `after-` images are this branch.

- **Sections** (`river-section`) show the ground as the engine builds it. The channel is cut to `floor` and built up
  to `bank`. The densities are interpolated on the engine's 4x8x4 lattice, and the map's water is filled into the
  air that is left. Red marks the map's ground; yellow marks the channel floor where it is below that ground.
- **Profiles** (`profile`) run down a river's centre line. Brown is the ground under the water and blue the water.
  Tan is the ground three channel widths out to either side.

| Image | What it shows |
| --- | --- |
| `*-falls-across` | across the stream just below Falls 1 (-20338 788) |
| `*-falls-along` | along the stream through the lip of Falls 1. After: a sheer headwall with a curtain of water from the plunge pool up to the pool above |
| `*-falls-profile` | four stretches through Falls 1. Before: 30-40 block steps, each with a gorge about 1000 blocks long below it. After: steps sized to the local fall of the land, so the gorges are shorter and shallower |
| `*-stream-across` | close up across the stream above the fall. Before: the 4-block lattice filled the narrow channel, leaving no water. After: channels at least 6 blocks wide and 4 deep in the middle stay open |
| `*-lowland-across` | across a 107 rain-km2 river at -980 4454 in low hills. After: a floodplain a block or two above the water, then concave sides |
| `*-lowland-profile` | down the same river |
