# Integration of the four playtest fixes (seed 20261112)

Branch `claude/ranges-integration-d54ca3`, cut from `main` at `d44f767`. It merges, in this order:

1. `claude/ranges-engine-glue-41e4f5`: far terrain from the Continents generator, water placed at `generate_proto`
   and in far columns, current only in water (issues 2, 5, 10)
2. `claude/ranges-climate-mosaic-96aeaa`: per-column climate mosaic, river-biome and riparian strips (issues 1, 3, 9)
3. `claude/ranges-river-valleys-56266b`: valleys, built waterfalls, wider channels, mixed beds (issues 4, 5, 8)
4. `claude/ranges-deltas-48310a`: small bayhead deltas down the drowned valleys (issues 6, 7)

## Conflicts and how they were resolved

| Where | What | Resolution |
| --- | --- | --- |
| `tools/preview/src/main.rs` usage text | climate's `patches`/`biomemap`/`biome` against rivers' `river-section`/`profile` | both kept |
| `continents/mod.rs` module list | `pub mod climate;` against `pub mod delta;` | both kept |
| `mod.rs` `column()`, after the river loop | rivers' fall curtain against the deltas' rewrite of the fan block | curtain first (unchanged), then the deltas' `delta::fan_at` block |
| `mod.rs` `column()`, after the cirques | rivers' `vale.apply` against the deltas' new plain and beds | valley shaping first, then the delta plain over it (the fan flattens the valley it sits in) |

Semantic checks on parts that merged cleanly:

- **River-biome valley and riparian strip against valley shaping.** `climate::valley(off)` and `climate::riparian`
  read `off` from the river loop, which now measures from the widened channel (`MIN_HALF`). Every lasting river
  (`flow >= RIVER`) is already wider than that minimum, so the strips are unchanged; the biome patch measure below
  matches the climate branch's own figures exactly.
- **Delta climate against the mosaic.** On the deltas branch `delta::climate` ran before the river-valley line. Here
  it runs after `climate::rivers` and `climate::lake`, so the fan's swamp push is applied last, over the mosaic and
  any riparian strip. It is still before `landform::shape`, which reads the climate. The delta apexes come out as
  `mangrove_swamp`.
- **Fall curtains and wider channels against `fill_proto`/`far_water`.** A curtain column sets `water` to the upper
  pool and `bottom` to the plunge pool's bed, with `floor` cut down to it. `terrain::water_span` fills the air from
  `bottom` up to `water`, and `fill_proto` marks the top block for a fluid update where a neighbour's water is lower.
  That is the same contract as any other wet column, so nothing changed in `terrain.rs` for it.
- **Delta distributaries and valley reach.** `tile.rs` sets the links' boxes (with `valley::reach`) after
  `delta::lay_out`, so distributary links get the valley reach too. The delta branch narrows the main river below
  each split, and the river branch's `MIN_HALF`/`MIN_DEPTH` floor still applies there.

## Wiring the branches left to the coordinator

- `ranges/native/terrain.rs`: a surface rule for the river branch's new bed value `STONE = 7` (`cover` 6.5..7.5).
  It lays the strata rock in its beds (the same sequence a steep face uses) one block deep on the floor. Without it,
  a stone bed fell through to the rock and vanilla rules.
- `ranges/tools/build_native.py` inlined a fixed list of `continents/` modules, so `climate`, `valley` and `delta`
  were missing from the bundle. It now inlines every `pub mod NAME;` that `continents/mod.rs` declares, and stops
  if that list and the files in `continents/` differ.

## Tests

`cargo test --offline --release --no-fail-fast --manifest-path ranges/tools/preview/Cargo.toml -- --include-ignored`
(MSVC environment loaded): all 25 tests in 11 targets pass. That includes `tile_golden`, which is `#[ignore]`d.

The two goldens were regenerated once, after the merge:

- `tests/column_golden.rs`: `0x2714_ad86_4676_3774` to `0x7665_d6f3_a036_28e7`
- `tests/tile_hashes.txt`: the climate hash changes on all nine tiles (the climate branch's sea-humidity spread).
  Height, receivers and lakes are unchanged.

## Combined numbers (seed 20261112)

| Measure | Result |
| --- | --- |
| Biome patches, land runs (`patches 20261112 -8000 0 40000 16 2000`) | median 416 blocks, p90 1792, length-weighted median 1552 (`main`: 1312 / 5328 / 4288) |
| Climate zones | median 1296, length-weighted 3648 (`main`: 1952 / 6160) |
| Delta 1 (playtest's 4449 33500) | apex 4714 34320, reach 265, fan radius 503, 1 distributary, 0.00% of 26,844 fan columns in isolated ponds |
| Delta 2 (playtest's -94511 -73995) | apex -93667 -73164, reach 171, fan radius 458, 2 distributaries, 0.23% of 21,758 fan columns in isolated ponds |
| Water over falls (80 tallest) | 76 falls, 9,219 blocks along them: 0 dry, 0 filled in, longest gap 0 |
| River beds | 16,576 wet river columns: gravel 45%, sand 45%, clay 7%, stone 3%, mud under 0.5% |
| Floodplains | 193 of 212 points beside lowland rivers on their floodplains |
| River valley slice (climate test) | 27,204 of 563,429 land columns, all by water |

The patch figures are the same as the climate branch's `biome-scale/patches-after.txt`, line for line.

### Per-column cost against `main`

Measured with `main`'s preview built from `git archive main` beside this branch's, on the same PC, alternating runs.
The PC was busy (a game was running), so single runs varied by up to 30%.

| Sample | `main` (median, min) | integration (median, min) | Change |
| --- | --- | --- | --- |
| `bench 20261112 1000000 0`: warm, mostly dry mountain, bay and cold coast, 6 runs | 3,328 ns, 2,808 ns | 3,976 ns, 3,307 ns | about +18 to +19% |
| River country, every block of 512 x 512 around 2113 27118, -980 4454 and -18749 752, best of 3 per run, 6 runs | 4,165 ns, 3,743 ns | 4,370 ns, 4,065 ns | about +5 to +9% |

The branches measured +35% (climate mosaic) and about +30% (river valleys, warm sample) on their own. The combined
cost here is lower than either of those, but the PC was busy, so treat it only as a sign that the cost did not
stack. Re-run on a quiet machine before relying on it.

## Build

`python ranges/tools/build_native.py --bundle DIR`, then
`horizon-mixins apply --workspace horizon-native-work/src-fdc87ae --mods DIR --out horizon-native-work/stage-integration`
(21 injections), then in the stage, with `vcvars64.bat` (VS 2022 Build Tools) loaded,
`cargo build --offline --locked --profile fast -p horizon-client --bin horizon-client -p horizon-client-lib --bin horizon-ctl`
with `CARGO_TARGET_DIR` set to a copy of the old stage's target, so the old playtest's hard-linked binary is left
alone. The build succeeded with no warnings from Ranges code. The playtest folder is
`Horizons/ranges-playtest-2`.
