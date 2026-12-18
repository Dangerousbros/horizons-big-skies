# The geothermal area's Rust probe

Makes the goldens the Java port's geothermal checks read (`java/ranges/src/headless/resources/goldens/`), from the
Rust map itself (`ranges/native/continents`, included by path, read-only): `geothermal-sites.txt`,
`geothermal-plans.txt`, `geothermal-places.txt`, `senses-pure.txt` and `geothermal-columns.txt.gz`, for the cells in
`geothermal-cells.txt` (seed 20261112).

The checks (`checks/Geothermal*Check`, `Senses*Check`) run the Java on **Rust's columns**: the sites are read from
the map's full columns, with the landforms, which the Java tree doesn't have yet. `geothermal-columns.txt.gz` holds
every column the sites of the covered cells read (8,248 of them, as `peaks::without(world.column)`), found by a loop:
the Java lists the points it reads, the probe dumps Rust's columns there, until no point is missing. Once the
landforms are ported, the same checks can run on the Java's own columns (drop `onRust`); the goldens stay valid.

## Running it

From the worktree, in PowerShell (the probe's target in a scratch folder, never in the repository):

```powershell
$env:CARGO_TARGET_DIR = "<scratch>\target"
cmd /c rcargo.cmd build --offline --release --manifest-path java/ranges/rust-probe/geothermal/Cargo.toml
$probe = "$env:CARGO_TARGET_DIR\release\geothermal-probe.exe"
cd java/ranges
$g = "src/headless/resources/goldens"
& $probe list 20261112 4                                   # the sites near the origin, to choose cells
& $probe sites  20261112 $g/geothermal-cells.txt $g/geothermal-sites.txt
& $probe plans  20261112 $g/geothermal-cells.txt $g/geothermal-plans.txt
& $probe places 20261112 $g/geothermal-cells.txt $g/geothermal-places.txt
& $probe pure $g/senses-pure.txt
& $probe plan 20261112 site -2 2 <out>                     # one site's every block, to find a difference
```

The columns' loop (after `gradlew -p java :ranges:headlessClasses`; `$jdk` the port's JDK):

```powershell
$cp = "build/classes/java/main;build/classes/java/headless;build/resources/main;build/resources/headless"
do {
  & $jdk/java -cp $cp horizons.ranges.headless.checks.GeothermalGoldens <scratch>/points.txt   # "missing N of M"
  & $probe columns 20261112 <scratch>/points.txt <scratch>/columns.txt
  # gzip <scratch>/columns.txt to $g/geothermal-columns.txt.gz, and copy it to build/resources/headless/goldens/
} until (the Java says "missing 0")
```

(It took five rounds: 8,044 points read on the Java's own columns, then 110, 72, 16, 6 and 0 more on Rust's.)

## What is compared

- `sites`: every field of every site and lone spring, floats as their bits. One double differs in its last bits:
  the Dead Sea lake's axis, which goes through `atan2` (8 ulps, Java's `Math.atan2` against the MSVC C runtime's);
  the check allows a relative 1e-12 on a dumped double and says how many lines needed it.
- `plans`: `geothermal::column` over each site's square on a made-up ground (`ground_at`, the same formula in
  Java), hashed: every block exact.
- `places`: `at`, `reach`, `edge`, `tree_kept` and `pool_out` on a lattice round each site (the distances quantised
  to 1/1024, as PORTING.md asks: they pass through `hypot` and the noise's sin and cos), and `senses::vents_near`
  beside each site, every field but a steam vent's y (the full column's ground, with the landforms).
- `pure`: `vanilla_temperature`, `geyser`, and the geyser watch through tests/senses.rs's play; and with each dumped
  column, ecology's `aridity` and `class` and senses' `wetness`, `sea_level`, the temperature told and the snow line.
