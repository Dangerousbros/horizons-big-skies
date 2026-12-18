# Rust probe: structure sites

Goldens for `horizons.ranges.map.Sites` (the port of `continents/sites.rs`), checked by
`SitesChoiceCheck` (`gradlew :ranges:mapCheck`).

`sites.rs` here is a copy of `ranges/native/continents/sites.rs` from the branch `claude/ranges-structure-sites`
(`git show claude/ranges-structure-sites:ranges/native/continents/sites.rs`), unchanged: this tree has no sites.rs.
The rest of the map is this tree's `ranges/native/continents/` (the same files as that branch's, apart from deep caves,
which sites.rs doesn't read, and the `pub mod sites;` line). `src/main.rs` compiles the copy inside a small module whose
`World` hands it the map's columns:

- `base`: the column without the landforms (`World::base_at_map` at the column's map point). The Java has that column
  now (`World.baseAtMap(World.mapPoint(x, z))`), and both sides read it, so this golden stays valid when the landforms
  land. This is the committed golden.
- `full`: the full column (`World::cached_column`), the one the game reads. Once the Java `World.cachedColumn` has the
  landforms, a `full` golden can be checked the same way (feed `Sites` `world::cachedColumn` instead of the base
  columns, and `mode full` in the check's first line).

Regenerate (MSVC environment loaded by the coordinating session's `rcargo.cmd`; the target folder outside the
repository):

```
set CARGO_TARGET_DIR=<a scratch folder>
cmd /c rcargo.cmd run --offline --release --manifest-path java/ranges/rust-probe/sites/Cargo.toml -- base java/ranges/src/headless/resources/goldens/sites-choices.txt
cmd /c rcargo.cmd run --offline --release --manifest-path java/ranges/rust-probe/sites/Cargo.toml -- full <scratch>/sites-full.txt
```

About 15 s to build and 12 s to run. `Cargo.lock` is the preview's, so it builds offline from the same crates.
