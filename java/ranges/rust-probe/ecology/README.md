# Ecology probe

A small Rust program that reads Ranges' own `ranges/native/continents/` (copied in at build time by `build.rs`, so the
Rust tree is never edited) and writes:

- `tables DIR`: the tree and plant tables (trees.rs, plants.rs) as TSV, for `java/ranges/src/main/resources/ranges/tables/`
  (see `java/ranges/TABLES.md`).
- `goldens DIR`: the parity goldens the `Ecology*Check` classes compare against (`ecology-tables`, `-species`,
  `-surface`, `-stands`, `-cover`, `-fields`, `-allows`, `-landmarks`).
- `columns DIR`: `ecology-columns.txt`, the functions of a column alone on the full Rust columns.

## Landforms

`build.rs` routes Rust's calls to the landforms' code (`landform::cover`, `landform::scatter`, `arch::near` and the
column's landforms) through `src/rec.rs`. It asks the real function while `rec::set_forms(true)` is set, and answers
"nothing" while it is false. Both `goldens` and `columns` run with the landforms **on**. The Java World ports them, so
the goldens hold Rust's real answers on peaks, volcanoes, arches, and the landforms' cover and scatter.

The off switch was needed only while the Java landforms were stubs. It stays so that a check can be bisected against a
world without landforms: set it to false in `main.rs`, regenerate into a scratch folder, and compare.

## Running

From the worktree, with the MSVC environment loaded (`vcvars64.bat`) and the target folder outside the repository:

```
set CARGO_TARGET_DIR=<a scratch folder>
cargo run --offline --release --manifest-path java/ranges/rust-probe/ecology/Cargo.toml -- goldens java/ranges/src/headless/resources/goldens
cargo run --offline --release --manifest-path java/ranges/rust-probe/ecology/Cargo.toml -- columns java/ranges/src/headless/resources/goldens
cargo run --offline --release --manifest-path java/ranges/rust-probe/ecology/Cargo.toml -- tables java/ranges/src/main/resources/ranges/tables
```

`goldens` takes about 16 s, `columns` about 4 s. Then `gradlew -p java :ranges:mapCheck` runs the checks.

The only values not bit-exact are f32 sines: Rust's `f32::sin` on Windows calls the C runtime's `sinf`, which is off by
one ulp for about 1 value in 20 000 (Java's is correctly rounded). The plant site's `sun` is one; EcologyAllowsCheck lets
an f32 there differ by up to 4 ulp, and says how many did (8 at the last run, landforms on). Every rule's answer still matched.
