# caves-deep probe

Writes the caves-deep goldens (`java/ranges/src/headless/resources/goldens/caves-deep-*.txt`) from the real Rust
(`ranges/native/continents`, read-only), checked by `CavesDeep{Regions,Sites,Chunks,Points}Check` (the run shared in
`CavesDeepParity`). The goldens are made with `--features full`: the real columns with the landforms and the real
geothermal sites, as the Java port has both. Without the feature `build.rs` switches those two off (the port's earlier
stubs); keep it for bisecting.

Run from this folder (MSVC environment loaded by rcargo.cmd; target dir in the scratch folder, never the repo):

    set CARGO_TARGET_DIR=<scratch>\caves-deep
    cmd /c rcargo.cmd run --offline --release --features full

What it writes:

- **regions**: the region cells `I`, `J` (region cells start at block 0): style, middle, radius, and the heart's shape,
  lake, bounds, every 3rd column's puts hashed, dark share.
- **sites**: the same cells as site cells (which start half a tile off, `deep::origin`): river or rift, box, every 2nd
  column's puts hashed, or why none.
- **chunks**: chunks filled over the made-up vanilla caves (`base`, copied exactly in `CavesDeepParity.base`): round the
  regions, the trial chambers' copper, each site's middle, each river's spring, first cascades and channel. Each is
  filled unsettled (`RANGES_SETTLE=off`) and settled; the line gives the settled blocks, pours, decoration, then the
  unsettled blocks and settle.rs `faults` over the chunk's deep band before and after settling. (The deep tier never
  pours: the pours are always empty.)
- **points**: every 48th column over the regions' patch (`PATCH`) and the sites' patch (`SPATCH`), and every 6th point
  of each river's course: region and band, the planned block at 9 heights, channel, current, the volumes near, the
  sense.

It prints the timings (region and site choice a cell cold, site choice warm, chunk fill and decoration cold and warm);
the Java check prints the same.

`caves-deep-probe scan` prints sites/hearts per 4 km square, to choose the cells (`I`, `J`, `PATCH` in main.rs).
