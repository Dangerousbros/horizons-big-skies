# Ranges release fixes (2026-12-14)

Branch `claude/ranges-release-fixes`, from `claude/modpack-synergy` **88ca848**. These are robustness fixes from the
release-gaps report (`Horizons/research/release-gaps/ranges.md`). They change neither the shape nor the look of the
terrain, with one deliberate exception: the worldgen heightmaps (item 5), which only moves what reads them to where
the ground really is.

## What, and the files

1. **The two failing suite tests were stale checks, not regressions.** Both were bisected by compiling the test at
   every commit that touched the code it reads (plain `rustc` in a scratch folder, no new cargo target).
   - `tile_arrays_match_baseline` (`ranges/tools/preview/tests/tile_hashes.txt`): the nine hashes are the same at
     every commit from 689570b (the baseline's own, reproduced exactly) through c7adabb, and all nine change at one
     commit only, **bacab24** (11-24, "glacial troughs and fjords, bigger deserts with a dry fringe"), then hold to
     88ca848. That commit moved the height, river and climate arrays on purpose, so the **baseline was regenerated** from
     88ca848's output. The caves and desert-caves work does not touch the tile.
   - `palette_meets_the_brief` (`tests/ecology.rs`): the smoothed biome-run median on seed 20261112 was **64** at
     stages 1-4 (77c85c5, a5854af), **56** after stage 6's coast and water forms (b8ecf62), 56 at b51b3ae, 60 at
     c7adabb, then **48 at bacab24** (bigger deserts with a patchy dry fringe: smaller patches on purpose), 48 at
     af98e45 and at 88ca848. Both drops are intended desert and coast work. Widening the smoothing would change how the
     world looks, so the **test's floor went from 60 to 45** (still catches a real fragmentation) and `ranges/docs/status.md`
     records 48 / p90 176 and why.
2. **S2, `home()` never panics** (`ranges/native/continents/mod.rs`). The `expect("tile 0 0")` is gone. A thread
   marked read-only (Big Skies' / Wilds' reader) that asks before worldgen has placed the world now gets 0 0, not
   cached, with a tile miss counted, so its read is thrown away like any other read that met an unbuilt tile (the
   same rule `built_round` already followed). Every other thread builds tile 0 0 and gets exactly the old home point;
   the impossible "built but empty" case logs once and returns 0 0 without caching.
3. **S3, seed sweep.** 30 random seeds (10 of them full 64-bit, some negative) through `ranges-preview streams SEED` and
   `ranges-preview tile SEED 0 0 8192` (biomes), each in its own process: **60 of 60 runs clean, no panic.** The
   `unwrap`s the report listed were read one by one; each is guarded by construction (the flood queue's occupied
   bits match non-empty buckets and the minimum key always lands in bucket 0; `runs[c]` is set for every channel cell
   before it is read; every run keeps at least 2 points; `max_by` runs over non-empty ranges; `boulders.rs:343` follows an
   `is_empty` check), so none was changed. Added as a suite test too:
   `tests/release.rs::thirty_more_seeds_build_without_a_panic` (30 more seeds: the ground on a 512-block grid over
   tile 0 0, and both cave tiers down every fourth column).
4. **S1, spawn.** New test `tests/release.rs::spawn_is_dry_land_over_50_seeds`: the report's 12 seeds and 38 more. At
   0 0: no water, not on a channel, ground at or above 63 (the sea stands to y 62), 10+ blocks from water, and in the
   3x3 columns round it no hollow and no cave block (air, water or lava) in the top 5 blocks. **50 of 50 pass.** Three
   seeds (1234, 8871068641759720747, -7962303939363300685) start on low land a block above the sea's surface, well
   back from the water; that is fine for vanilla's spawn search. `find_home` now, if tile 0 0 has no land at all,
   searches the eight tiles round it the same way (best cell first, then any land, nearest tile 0 0's centre) instead
   of putting the player on the open sea, and logs once; with land in tile 0 0 the result is the same as before. A
   `continents::forget(seed)` (tests only) lets the many-seed tests free each map.
5. **Worldgen heightmaps after `fill_proto`** (`ranges/native/terrain.rs`, `ranges/tools/probe/heightmap_probe.rs`,
   `tools/build_modpack.py --heightmap-probe`). The engine primes WORLD_SURFACE_WG and OCEAN_FLOOR_WG before Ranges'
   RETURN on `generate_proto`; from Terrain on, `set_block_worldgen` updates only the four final maps, so after the
   streams, banks, sea and caves were written the Wg maps still showed the old ground. Decoration reads them
   (`feature_region.rs` `height()`, re-primed only when missing), and so do Ranges' own springs and lava
   (`hooks/feature_terrain.rs`). `fill_proto` now re-primes both Wg maps once per chunk after its writes, on
   Continents overworld chunks only (vanilla, flat and other dimensions return before it). The probe generates chunks
   on streams, coasts, hollows and dry land and compares the stored Wg maps with a fresh prime from the blocks, once
   as built and once in a child with `RANGES_WG_HEIGHTMAPS=stale` (the old behaviour, for the measure only).
   Structure *starts* take their height from the noise generator's own height function before the chunk exists; that
   is the structure-sites session's area and is not changed here.
6. **S5, docs.** `ranges/docs/world-scale.md` gets a dated note: the study was at N 1024 x CELL 250 (256 km tiles,
   EDGE 3000, BLEND 6000); today a tile is N 512 x CELL 32 = 16,384 blocks, EDGE 300, BLEND 500, MARGIN 900. The
   continents README's "Tiles" and "The spawn" bullets are corrected the same way, with "the map continues as sea
   between 16 km tiles" and the new spawn fallback.

## S4, the walled river (30-minute search): not fixed

No exact match for screenshot 40 (a straight grey wall of ragged-topped columns along one bank of a ~3-wide desert-edge
stream). Best candidate on seed 20261112: **5332 4936** (t 0.35, h -0.32, water y 80): a wall 17-19 high within 1-4
blocks of one bank, running about 25 blocks N-S at x ~5330 (z 4910-4934). Reproduce with
`ranges-preview grid 20261112 5330 4915 12 1` and `ranges-preview col 20261112 5332 4936 5332 4942`. A second, 5688 3984,
is a box canyon (walls on both sides), not this fault. Likely mechanism, not confirmed by a build: the slot gorge in
`mod.rs` (`GORGE`, up to 16 blocks: small streams, level over 75, in layered country rise sheer within 1-2 blocks of
the water); where the land on the other bank is low the cone leaves the wall on one side only. Next step: a build with
the gorge term off at 5332 4936. For the release notes: "a one-sided rock wall can stand beside small streams in
layered dry country".

## Proof

- **Ranges suite, before (88ca848):** 72 passed, 2 failed (`tile_arrays_match_baseline`, `palette_meets_the_brief`).
- **Ranges suite, after:** **76 passed, 0 failed** (the 74 before plus the two new `release.rs` tests; `cargo test --offline --release --no-fail-fast --manifest-path ranges/tools/preview/Cargo.toml -- --include-ignored`).
- **Bisects:** tile hashes at 15 commits 689570b..88ca848; palette median at 8 commits (numbers above).
- **Seed sweep (CLI, 88ca848 binary):** 30 seeds x (`streams`, `tile`): 60/60 clean.
- **Game build:** BUILD_RESULTS

## Gaps

- The no-land fallback in `find_home` is untested in practice: no seed met has a landless tile 0 0.
- `home()`'s read-only path is checked by reading, not by a run that reaches it before tile 0 0 is built.
- The heightmap fix is proved off-game by the probe; not seen in game (villages' street heights, springs by streams).
- S4 not found for certain; see above.
