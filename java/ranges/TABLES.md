# Frozen tables

Ranges' tree and plant libraries are generated: `ranges/tools/trees.py` writes `ranges/native/continents/trees.rs`
and `ranges/tools/plants.py` writes `plants.rs`. The Java port does not generate them again. It reads the same tables,
frozen as resources, once on first use (`Trees`, `Plants` in `horizons.ranges.map`).

## Files

Under `src/main/resources/ranges/tables/`, tab-separated. The first line is a `#` comment saying where the file came
from. Floats are written as Rust's `{:?}` writes them (the shortest text that reads back to the same f32).

| File | Rust | Columns |
|---|---|---|
| `trees/woods.tsv` | `trees::WOODS` | wood |
| `trees/forms.tsv` | `trees::FORMS` | placed feature, kind (Rust's variant name), wood (index into woods), candidates a chunk |
| `trees/biomes.tsv` | `trees::BIOMES` | biome, grove bias, `form:weight,...` |
| `trees/far.tsv` | `trees::FAR` | log, leaves, height, height variation, crown radius (one row per form; empty names where the far terrain draws nothing) |
| `trees/landmarks.tsv` | `trees::LANDMARKS` | form, habitat, cell, radius, fill, trees a chunk, spacing |
| `trees/stock.tsv` | `trees::STOCK` | vanilla tree placed feature |
| `plants/plants.tsv` | `plants::PLANTS` | placed feature, community (Rust's variant name) |
| `plants/biomes.tsv` | `plants::BIOMES` | biome, `plant:weight,...` |

## Regenerating

When trees.py or plants.py change:

1. Run the Python as Ranges always has (it rewrites `trees.rs`, `plants.rs` and the worldgen JSON under
   `ranges/native/worldgen/`).
2. Run the converter, the ecology probe's `tables` mode (how to build it: `rust-probe/ecology/README.md`):

   ```
   cargo run --offline --release --manifest-path java/ranges/rust-probe/ecology/Cargo.toml -- tables java/ranges/src/main/resources/ranges/tables
   ```

3. Copy the worldgen JSON again: `ranges/native/worldgen/feature/` and `placed_feature/` to
   `src/main/resources/data/ranges/worldgen/feature/` and `placed_feature/` (as they are; they are already 26.4's
   format).
4. Run the probe's `goldens` mode too (the tables' hash and the stands are in the goldens), then
   `gradlew -p java :ranges:mapCheck`. EcologyTablesCheck hashes every loaded row and must match.
